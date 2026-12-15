//! kento: a tracer that turns a scanned artwork into flat vector shapes, byte-identical on every machine.
//!
//! The pixel stage, `pixels`, is being built operation by operation: so far it makes the ink grid. Every image
//! operation is kento's own code, so its arithmetic is the same on every platform. Decoding is the exception: it
//! goes through zune-jpeg and `image` (`decode`), and the tests check its output on each platform CI runs on.

pub mod blocks;
pub mod decode;
pub mod error;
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
    /// The files a caller reads: so far `blocks.pgm`, each pixel's ink. The line and the spray are still to come.
    pub outputs: Vec<File>,
    /// Every intermediate picture, numbered in the order they are made, for comparing two machines' output.
    pub stages: Vec<File>,
}

/// The pixel stage on one original, from the bytes of its file and its settings.
pub fn pixels(original: &[u8], settings: &Settings) -> Result<Pixels, Error> {
    // Each picture is written out as a stage once made, and dropped once the next is made from it, so the large
    // ones aren't all held at once.
    let decoded = decode::decode(original)?;
    let mut stages = vec![("1-decoded.ppm".to_string(), netpbm::ppm(&decoded))];
    let flat = rectify::rectified(&decoded, &settings.rectify)?;
    drop(decoded);
    stages.push(("2-rectified.ppm".to_string(), netpbm::ppm(&flat)));
    let blocks = resize::resized(&flat, settings.blocks.width, settings.blocks.height);
    stages.push(("3-blocks-sized.ppm".to_string(), netpbm::ppm(&blocks)));
    if let Some(k) = &settings.key {
        let key = resize::resized(&flat, k.width, k.height);
        stages.push(("3-key-sized.ppm".to_string(), netpbm::ppm(&key)));
    }
    drop(flat);
    // Sorting into inks: the median, then each pixel's nearest ink, then the mode of the inks. The pictures
    // made from the median share the numbers 5 and 6 with their free-ink counterparts, as `only` makes them.
    let made = blocks::sorted(blocks, settings);
    let most = (settings.inks.len() - 1) as u8;
    stages.push(("4-median.ppm".to_string(), netpbm::ppm(&made.median)));
    stages.push(("5-mapped.pgm".to_string(), netpbm::pgm(&made.mapped, most)));
    stages.push(("6-mode.pgm".to_string(), netpbm::pgm(&made.moded, most)));
    if let Some((mapped, moded)) = &made.free {
        stages.push(("5-free-mapped.pgm".to_string(), netpbm::pgm(mapped, most)));
        stages.push(("6-free-mode.pgm".to_string(), netpbm::pgm(moded, most)));
    }
    Ok(Pixels {
        outputs: vec![("blocks.pgm".to_string(), netpbm::pgm(&made.grid, most))],
        stages,
    })
}
