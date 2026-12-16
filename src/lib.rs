//! kento: a tracer that turns a scanned artwork into flat vector shapes, byte-identical on every machine.
//!
//! The pixel stage, `pixels`, makes the ink grid, the line and the spray. Every image operation is kento's own
//! code, so its arithmetic is the same on every platform. Decoding is the exception: it goes through zune-jpeg and
//! `image` (`decode`), and the tests check its output on each platform CI runs on.
//!
//! The curve stage, `curves`, makes a trace from those grids. So far it reads and checks them and writes the
//! paper's layer; the inks' outlines, the line and the spray follow.

pub mod blocks;
pub mod decode;
pub mod error;
pub mod key;
pub mod netpbm;
pub mod raster;
pub mod rectify;
pub mod resize;
pub mod settings;
pub mod trace;
pub mod window;

pub use error::Error;
pub use settings::Settings;

/// One file the pixel stage writes: its name and its bytes.
pub type File = (String, Vec<u8>);

/// What the pixel stage made of one original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    /// The files a caller reads: `blocks.pgm`, each pixel's ink, and `line.pgm` and `spray.pgm` when the settings
    /// ask for them.
    pub outputs: Vec<File>,
    /// Every intermediate picture, numbered in the order they are made, for comparing two machines' output. Empty
    /// when the stages were skipped.
    pub stages: Vec<File>,
}

/// Whether the pixel stage keeps its intermediate pictures. Each copy is as large as the picture it shows, so it is
/// made only when a caller wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stages {
    Kept,
    Skipped,
}

impl Stages {
    /// The stage `name`, its bytes made by `picture` only if stages are kept.
    fn file(self, name: &str, picture: impl FnOnce() -> Vec<u8>) -> Option<File> {
        (self == Stages::Kept).then(|| (name.to_string(), picture()))
    }
}

/// The pixel stage on one original, from the bytes of its file and its settings. The bytes are taken, so they are
/// freed once decoded.
pub fn pixels(original: Vec<u8>, settings: &Settings, keep: Stages) -> Result<Pixels, Error> {
    // Each picture is written out as a stage once made, if stages are kept, and dropped once the next is made from
    // it, so the large ones aren't all held at once.
    let decoded = decode::decode(&original)?;
    drop(original);
    let mut stages = Vec::new();
    stages.extend(keep.file("1-decoded.ppm", || netpbm::ppm(&decoded)));
    let flat = rectify::rectified(decoded, &settings.rectify)?;
    stages.extend(keep.file("2-rectified.ppm", || netpbm::ppm(&flat)));
    let blocks = resize::resized(&flat, settings.blocks.width, settings.blocks.height);
    stages.extend(keep.file("3-blocks-sized.ppm", || netpbm::ppm(&blocks)));
    // The key picture is kept as grey, a third of its size, until the ink grid it is read over is made; with neither
    // a line nor a spray asked for, nothing is found in it.
    let mut key_grey = None;
    if let Some(k) = &settings.key {
        let key = resize::resized(&flat, k.width, k.height);
        stages.extend(keep.file("3-key-sized.ppm", || netpbm::ppm(&key)));
        if settings.line.is_some() || settings.spray.is_some() {
            key_grey = Some(key::grey(&key));
        }
    }
    drop(flat);
    // Sorting into inks: the median, then each pixel's nearest ink, then the mode of the inks. The pictures
    // made from the median share the numbers 5 and 6 with their free-ink counterparts, as `only` makes them.
    let most = (settings.inks.len() - 1) as u8;
    // Only the ink grid outlives this block: the pictures it was made through are dropped with it.
    let grid = {
        let made = blocks::sorted(blocks, settings);
        stages.extend(keep.file("4-median.ppm", || netpbm::ppm(&made.median)));
        stages.extend(keep.file("5-mapped.pgm", || netpbm::pgm(&made.mapped, most)));
        stages.extend(keep.file("6-mode.pgm", || netpbm::pgm(&made.moded, most)));
        if let Some((mapped, moded)) = &made.free {
            stages.extend(keep.file("5-free-mapped.pgm", || netpbm::pgm(mapped, most)));
            stages.extend(keep.file("6-free-mode.pgm", || netpbm::pgm(moded, most)));
        }
        made.grid
    };
    let mut outputs = vec![("blocks.pgm".to_string(), netpbm::pgm(&grid, most))];
    // The line and the spray, found in the key's grey: the spray is kept over the final ink grid.
    if let Some(grey) = key_grey {
        let found = key::found(grey, settings, &grid, keep);
        outputs.extend(found.outputs);
        stages.extend(found.stages);
    }
    Ok(Pixels { outputs, stages })
}

/// The grids the curve stage reads, each the bytes of a binary PGM as the pixel stage writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grids {
    /// `blocks.pgm`: each pixel's ink, at the blocks' size.
    pub blocks: Vec<u8>,
    /// `line.pgm`, 0 or 1 at the key's size: needed when the settings' `curves` has a `line`.
    pub line: Option<Vec<u8>>,
    /// `spray.pgm`, likewise for `spray`.
    pub spray: Option<Vec<u8>>,
}

/// A grid read from `bytes`, refused unless it is `width` × `height` with no pixel over `most`.
fn grid(
    name: &str,
    bytes: &[u8],
    [width, height]: [u32; 2],
    most: u8,
    holds: &str,
) -> Result<raster::Grey, Error> {
    let (read, _) = netpbm::read_pgm(name, bytes)?;
    if (read.width, read.height) != (width, height) {
        return Err(Error::Grid(format!(
            "{name}: it is {} × {}, and the settings give {width} × {height}",
            read.width, read.height
        )));
    }
    if let Some(over) = read.data.iter().find(|&&v| v > most) {
        return Err(Error::Grid(format!(
            "{name}: it holds a pixel of {over}, and {holds}"
        )));
    }
    Ok(read)
}

/// The curve stage: the trace of the grids, as its text. The settings must have `curves`. Each grid is checked
/// against them before anything is traced: its size, and that every pixel is an ink or, in a mask, 0 or 1.
pub fn curves(grids: &Grids, settings: &Settings) -> Result<String, Error> {
    let (Some(curves), Some(names)) = (&settings.curves, &settings.names) else {
        return Err(Error::Settings(
            "curves and names are needed to trace the grids".into(),
        ));
    };
    let b = &settings.blocks;
    let last = (settings.inks.len() - 1) as u8;
    let _blocks = grid(
        "blocks.pgm",
        &grids.blocks,
        [b.width, b.height],
        last,
        &format!("the last of the {} inks is {last}", settings.inks.len()),
    )?;
    for (name, asked, given) in [
        ("line", curves.line.is_some(), &grids.line),
        ("spray", curves.spray.is_some(), &grids.spray),
    ] {
        if !asked {
            continue;
        }
        let file = format!("{name}.pgm");
        let Some(bytes) = given else {
            return Err(Error::Grid(format!(
                "{file}: curves.{name} needs it, and it wasn't given"
            )));
        };
        // `settings::parse` refuses a line or a spray without a key
        let key = settings.key.as_ref().expect("a line or a spray has a key");
        grid(&file, bytes, [key.width, key.height], 1, "a mask is 0 or 1")?;
    }
    let scale = u64::from(curves.grid);
    let (width, height) = (
        u64::from(settings.frame[0]) * scale,
        u64::from(settings.frame[1]) * scale,
    );
    let layers = [trace::Layer {
        name: names[0].clone(),
        fill: settings.inks[0].hex(),
        d: trace::paper(width, height),
    }];
    Ok(trace::document(width, height, &layers))
}

#[cfg(test)]
mod curve_tests {
    use super::*;
    use raster::Grey;

    const SETTINGS: &str = r##"{"version": 1, "frame": [6, 4], "inks": ["#f7e8d0", "#1B2A4A", "#6F9FB5"],
        "names": ["paper", "night", "sea"],
        "blocks": {"width": 3, "height": 2, "median": 0, "mode": 0},
        "key": {"width": 4, "height": 3, "window": 3}, "line": {"threshold": 6},
        "spray": {"threshold": 3, "over": [1]},
        "curves": {"grid": 2, "tolerance": 1.3, "min_area": 1,
                   "line": {"fill": "#101010", "tolerance": 1, "min_area": 1},
                   "spray": {"fill": "#FFFFFF", "tolerance": 1, "min_area": 1}}}"##;

    fn grids() -> Grids {
        let mask = netpbm::pgm(
            &Grey::new(4, 3, vec![0, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0, 1]),
            1,
        );
        Grids {
            blocks: netpbm::pgm(&Grey::new(3, 2, vec![0, 1, 2, 2, 1, 0]), 2),
            line: Some(mask.clone()),
            spray: Some(mask),
        }
    }

    fn refused(grids: &Grids, settings: &str) -> String {
        match curves(grids, &settings::parse(settings).unwrap()) {
            Err(e) => e.to_string(),
            Ok(text) => panic!("expected a refusal, got {text}"),
        }
    }

    #[test]
    fn the_paper_is_laid_at_the_frame_times_the_grid() {
        let text = curves(&grids(), &settings::parse(SETTINGS).unwrap()).unwrap();
        assert_eq!(
            text,
            "{\"width\":12,\"height\":8,\"layers\":[{\"name\":\"paper\",\"fill\":\"#F7E8D0\",\"d\":\"M0 0h12v8h-12z\"}]}\n"
        );
    }

    #[test]
    fn settings_without_curves_trace_nothing() {
        let plain = SETTINGS.replace(r#""names": ["paper", "night", "sea"],"#, "");
        let plain = &plain[..plain.find(r#""curves""#).unwrap()];
        let plain = format!("{} }}", plain.trim_end().trim_end_matches(','));
        assert_eq!(
            refused(&grids(), &plain),
            "settings: curves and names are needed to trace the grids"
        );
    }

    #[test]
    fn a_grid_is_the_size_the_settings_give() {
        let mut given = grids();
        given.blocks = netpbm::pgm(&Grey::new(2, 3, vec![0, 1, 2, 2, 1, 0]), 2);
        assert_eq!(
            refused(&given, SETTINGS),
            "blocks.pgm: it is 2 × 3, and the settings give 3 × 2"
        );
        let mut given = grids();
        given.spray = Some(netpbm::pgm(&Grey::new(3, 2, vec![0; 6]), 1));
        assert_eq!(
            refused(&given, SETTINGS),
            "spray.pgm: it is 3 × 2, and the settings give 4 × 3"
        );
    }

    #[test]
    fn a_pixel_is_an_ink_or_in_a_mask_0_or_1() {
        let mut given = grids();
        given.blocks = netpbm::pgm(&Grey::new(3, 2, vec![0, 1, 2, 3, 1, 0]), 255);
        assert_eq!(
            refused(&given, SETTINGS),
            "blocks.pgm: it holds a pixel of 3, and the last of the 3 inks is 2"
        );
        let mut given = grids();
        given.line = Some(netpbm::pgm(
            &Grey::new(4, 3, vec![0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0]),
            255,
        ));
        assert_eq!(
            refused(&given, SETTINGS),
            "line.pgm: it holds a pixel of 255, and a mask is 0 or 1"
        );
    }

    #[test]
    fn a_mask_is_needed_only_by_its_layer() {
        let mut given = grids();
        given.line = None;
        assert_eq!(
            refused(&given, SETTINGS),
            "line.pgm: curves.line needs it, and it wasn't given"
        );
        // with no spray layer asked for, a spray that is no PGM is never read
        let unsprayed = SETTINGS.replace(
            r##",
                   "spray": {"fill": "#FFFFFF", "tolerance": 1, "min_area": 1}"##,
            "",
        );
        assert_ne!(unsprayed, SETTINGS);
        let mut given = grids();
        given.spray = Some(b"not a picture".to_vec());
        assert!(curves(&given, &settings::parse(&unsprayed).unwrap()).is_ok());
    }

    #[test]
    fn a_grid_that_is_no_pgm_is_refused_by_name() {
        let mut given = grids();
        given.blocks.truncate(given.blocks.len() - 1);
        assert!(refused(&given, SETTINGS).starts_with("blocks.pgm: it is cut short"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipping_the_stages_changes_no_output() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        // `only`, a line and a spray, so every branch that makes a stage is taken
        let settings = settings::parse(
            r##"{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A", "#6F9FB5"],
                 "blocks": {"width": 140, "height": 100, "median": 3, "mode": 3,
                            "only": [{"ink": 2, "boxes": [[0, 0, 300, 200]]}]},
                 "key": {"width": 70, "height": 50, "smooth": 3, "window": 5},
                 "line": {"threshold": 6}, "spray": {"threshold": 3.5, "over": [1, 2]}}"##,
        )
        .unwrap();
        let kept = pixels(original.to_vec(), &settings, Stages::Kept).unwrap();
        let skipped = pixels(original.to_vec(), &settings, Stages::Skipped).unwrap();
        assert_eq!(kept.outputs, skipped.outputs);
        assert_eq!(kept.outputs.len(), 3);
        // the three pictures before sorting, the key's size, five from sorting and six from the key
        assert_eq!(kept.stages.len(), 15);
        assert!(skipped.stages.is_empty());
    }
}
