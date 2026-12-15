//! kento: a tracer that turns a scanned artwork into flat vector shapes, byte-identical on every machine.
//!
//! The pixel stage, `pixels`, is being built operation by operation. Every image operation is kento's own code,
//! so its arithmetic is the same on every platform. Decoding is the exception: it goes through zune-jpeg and
//! `image` (`decode`), and the tests check its output on each platform CI runs on.

pub mod decode;
pub mod error;
pub mod netpbm;
pub mod raster;
pub mod rectify;
pub mod resize;
pub mod settings;

pub use error::Error;
pub use settings::Settings;

/// One file the pixel stage writes: its name and its bytes.
pub type File = (String, Vec<u8>);

/// What the pixel stage made of one original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    /// The files a caller reads: so far none, until the inks and the line are found.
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
    Ok(Pixels {
        outputs: Vec::new(),
        stages,
    })
}
