//! kento: a tracer that turns a scanned artwork into flat vector shapes, byte-identical on every machine.
//!
//! The pixel stage, `pixels`, makes the ink grid, the line and the spray. Every image operation is kento's own
//! code, so its arithmetic is the same on every platform. Decoding is the exception: it goes through zune-jpeg and
//! `image` (`decode`), and the tests check its output on each platform CI runs on.

pub mod blocks;
pub mod decode;
pub mod error;
pub mod key;
pub mod netpbm;
pub mod raster;
pub mod rectify;
pub mod resize;
pub mod settings;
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
