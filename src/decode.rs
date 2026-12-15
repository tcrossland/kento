//! The original, decoded to 8-bit sRGB. JPEG and PNG are the formats read; any other is refused.

use crate::error::Error;
use crate::raster::Rgb;

/// The original's pixels, from the bytes of its file. Grey and 16-bit pictures become 8-bit RGB, and an alpha
/// channel is dropped. The pixels are taken as they are stored: no colour profile is applied, and an EXIF
/// orientation is not, as ImageMagick doesn't without being asked.
pub fn decode(file: &[u8]) -> Result<Rgb, Error> {
    let format = image::guess_format(file).map_err(|e| Error::Decode(e.to_string()))?;
    if !matches!(format, image::ImageFormat::Jpeg | image::ImageFormat::Png) {
        return Err(Error::Decode(format!(
            "{format:?} is not read: only JPEG and PNG are"
        )));
    }
    let picture = image::load_from_memory_with_format(file, format)
        .map_err(|e| Error::Decode(e.to_string()))?
        .into_rgb8();
    let (width, height) = picture.dimensions();
    Ok(Rgb::new(width, height, picture.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_no_picture_is_refused() {
        assert!(matches!(decode(b"not a picture"), Err(Error::Decode(_))));
    }

    #[test]
    fn a_format_other_than_jpeg_or_png_is_refused() {
        let gif = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;";
        assert!(
            matches!(decode(gif), Err(Error::Decode(why)) if why.contains("only JPEG and PNG"))
        );
    }
}
