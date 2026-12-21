//! The original, decoded to 8-bit sRGB. JPEG and PNG are the formats read; any other is refused.
//!
//! JPEG goes to kento-jpeg, kento's own decoder crate: it gives libjpeg-turbo's pixels or refuses the file, and a
//! file cut short is refused rather than decoded from padding. PNG goes through `image`, the one decoder kento
//! doesn't write.

use std::io::Cursor;

use crate::error::Error;
use crate::raster::Rgb;

/// The widest and tallest original read, in pixels.
pub const MOST_SIDE: u32 = 16_384;
/// The most pixels an original may have: 150 megapixels, 450 MB once decoded. A run's peak memory is several
/// times that. The sizes the settings resize to are held to less (`settings::MOST_SIZE_PIXELS`).
pub const MOST_PIXELS: u64 = 150_000_000;
/// The longest file read as an original: 512 MiB. It holds an 8-bit RGB PNG of `MOST_PIXELS` that doesn't compress
/// at all, with room to spare; one with an alpha channel or 16 bits a channel that barely compresses may be refused.
pub const MOST_BYTES: u64 = 512 * 1024 * 1024;

/// The original's pixels, from the bytes of its file. Grey and 16-bit pictures become 8-bit RGB, and an alpha
/// channel is dropped. The pixels are taken as they are stored: no colour profile is applied, and an EXIF
/// orientation is not, as ImageMagick doesn't without being asked. A file longer than `MOST_BYTES` is refused, and
/// one over `MOST_SIDE` a side or `MOST_PIXELS` in all is refused before its pixels are decoded.
///
/// # Errors
///
/// `Error::Decode` if the file is over `MOST_BYTES`, isn't a JPEG or PNG, is over `MOST_SIDE` a side or `MOST_PIXELS`
/// in all, is cut short, or can't be decoded.
pub fn decode(file: &[u8]) -> Result<Rgb, Error> {
    decoded(file, false)
}

/// As `decode`, but a picture with any pixel that isn't opaque is refused, since what lies behind it is unknown: a
/// PNG's alpha channel, or the transparency (`tRNS`) the decoder makes one of, must be at its most everywhere. A
/// JPEG has no alpha.
pub(crate) fn decode_opaque(file: &[u8]) -> Result<Rgb, Error> {
    decoded(file, true)
}

/// As `decode`, refusing a picture that isn't opaque if `opaque`.
fn decoded(file: &[u8], opaque: bool) -> Result<Rgb, Error> {
    if file.len() as u64 > MOST_BYTES {
        return Err(Error::Decode(format!(
            "its file is over {} MiB, the most kento reads",
            MOST_BYTES / (1024 * 1024)
        )));
    }
    match image::guess_format(file) {
        Ok(image::ImageFormat::Jpeg) => jpeg(file),
        Ok(image::ImageFormat::Png) => png(file, opaque),
        Ok(other) => Err(Error::Decode(format!(
            "{other:?} is not read: only JPEG and PNG are"
        ))),
        Err(e) => Err(Error::Decode(e.to_string())),
    }
}

fn jpeg(file: &[u8]) -> Result<Rgb, Error> {
    let failed = |e: kento_jpeg::Error| Error::Decode(format!("JPEG: {e}"));
    // limits wide open: `within` refuses a picture too large in kento's words, before any pixel is decoded
    let limits = kento_jpeg::Limits {
        most_side: u32::MAX,
        most_pixels: u64::MAX,
    };
    let jpeg = kento_jpeg::open(file, limits).map_err(failed)?;
    let (width, height) = within(u64::from(jpeg.width()), u64::from(jpeg.height()))?;
    let data = jpeg.decode().map_err(failed)?;
    Ok(Rgb::of(width, height, data))
}

fn png(file: &[u8], opaque: bool) -> Result<Rgb, Error> {
    let failed = |e: image::ImageError| Error::Decode(format!("PNG: {e}"));
    // `into_decoder` reads only the header: the size is checked before any pixel is decoded
    let reader = image::ImageReader::with_format(Cursor::new(file), image::ImageFormat::Png);
    let decoder = reader.into_decoder().map_err(failed)?;
    let (width, height) = image::ImageDecoder::dimensions(&decoder);
    within(width as u64, height as u64)?;
    let picture = image::DynamicImage::from_decoder(decoder).map_err(failed)?;
    if opaque && !is_opaque(&picture) {
        return Err(Error::Decode(
            "PNG: it has pixels that aren't opaque: render it on a background, as `rsvg-convert -b white` does"
                .into(),
        ));
    }
    let picture = picture.into_rgb8();
    let (width, height) = picture.dimensions();
    Ok(Rgb::of(width, height, picture.into_raw()))
}

/// Whether every pixel of a decoded PNG is opaque: it has no alpha, or its alpha is at its most everywhere.
fn is_opaque(picture: &image::DynamicImage) -> bool {
    use image::DynamicImage::{ImageLumaA8, ImageLumaA16, ImageRgba8, ImageRgba16};
    match picture {
        _ if !picture.color().has_alpha() => true,
        ImageLumaA8(p) => p.pixels().all(|a| a[1] == u8::MAX),
        ImageRgba8(p) => p.pixels().all(|a| a[3] == u8::MAX),
        ImageLumaA16(p) => p.pixels().all(|a| a[1] == u16::MAX),
        ImageRgba16(p) => p.pixels().all(|a| a[3] == u16::MAX),
        // a PNG decodes to none of the others with alpha; refused rather than guessed at
        _ => false,
    }
}

/// The size, if an original that size is read.
fn within(width: u64, height: u64) -> Result<(u32, u32), Error> {
    if width == 0 || height == 0 {
        return Err(Error::Decode(format!(
            "it is {width} × {height}: no pixels"
        )));
    }
    if width > MOST_SIDE as u64 || height > MOST_SIDE as u64 || width * height > MOST_PIXELS {
        return Err(Error::Decode(format!(
            "it is {width} × {height}: kento reads up to {MOST_SIDE} pixels a side and {} megapixels",
            MOST_PIXELS / 1_000_000
        )));
    }
    Ok((width as u32, height as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{FIXTURES}/{name}")).unwrap()
    }

    /// A PNG of `width` × `height` grey pixels, all 0.
    fn grey_png(width: u32, height: u32) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(png::ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![0; width as usize * height as usize])
            .unwrap();
        writer.finish().unwrap();
        file
    }

    /// The start of a PNG that says it is `width` × `height`: its header and an empty first block of pixels,
    /// all a decoder reads before it decodes any pixel.
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(png::ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer.write_chunk(png::chunk::IDAT, &[]).unwrap();
        drop(writer);
        file
    }

    #[test]
    fn a_file_too_long_is_refused_whatever_it_holds() {
        // zeroed pages the system never has to find: only the length is looked at
        let most = MOST_BYTES as usize;
        let refused = decode(&vec![0; most + 1]);
        assert!(
            matches!(&refused, Err(Error::Decode(why)) if why.contains("over 512 MiB")),
            "{refused:?}"
        );
        let at_the_limit = decode(&vec![0; most]);
        assert!(
            matches!(&at_the_limit, Err(Error::Decode(why)) if !why.contains("MiB")),
            "{at_the_limit:?}"
        );
    }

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

    #[test]
    fn a_truncated_jpeg_is_refused() {
        let whole = fixture("great-wave.jpg");
        assert!(decode(&whole).is_ok());
        // cut by a few bytes, the last block would otherwise be decoded from padding
        for cut in [1, 6, 12, 100_000] {
            let short = &whole[..whole.len() - cut];
            assert!(
                matches!(decode(short), Err(Error::Decode(why)) if why.starts_with("JPEG: ")),
                "cut {cut}"
            );
        }
    }

    #[test]
    fn a_jpeg_too_large_is_refused_in_kentos_words() {
        let refused = decode(&fixture("too-wide.jpg"));
        assert!(
            matches!(&refused, Err(Error::Decode(why)) if why.contains("20000 × 10: kento reads")),
            "{refused:?}"
        );
    }

    #[test]
    fn a_truncated_png_is_refused() {
        let whole = fixture("great-wave-crop.png");
        assert!(matches!(
            decode(&whole[..whole.len() / 2]),
            Err(Error::Decode(_))
        ));
    }

    /// A 2 × 1 PNG of `colour` and its `pixels`, with `trns` as its transparency if given.
    fn png_of(colour: png::ColorType, pixels: &[u8], trns: Option<&[u8]>) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 2, 1);
        encoder.set_color(colour);
        if let Some(trns) = trns {
            encoder.set_trns(trns.to_vec());
        }
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(pixels).unwrap();
        writer.finish().unwrap();
        file
    }

    #[test]
    fn a_picture_with_a_pixel_that_isnt_opaque_is_refused_where_an_original_is_read() {
        use png::ColorType::{GrayscaleAlpha, Rgb as RgbColour, Rgba};
        let refused = |file: &[u8]| {
            let opaque = decode_opaque(file);
            assert!(
                matches!(&opaque, Err(Error::Decode(why)) if why.contains("aren't opaque")),
                "{opaque:?}"
            );
            // as an original, the alpha is dropped
            assert_eq!(decode(file).unwrap().data, [1, 2, 3, 4, 5, 6]);
        };
        refused(&png_of(Rgba, &[1, 2, 3, 255, 4, 5, 6, 254], None));
        refused(&png_of(Rgba, &[1, 2, 3, 0, 4, 5, 6, 255], None));
        // a colour key (`tRNS`) makes the second pixel transparent
        refused(&png_of(
            RgbColour,
            &[1, 2, 3, 4, 5, 6],
            Some(&[0, 4, 0, 5, 0, 6]),
        ));
        let grey = png_of(GrayscaleAlpha, &[7, 255, 8, 128], None);
        assert!(decode_opaque(&grey).is_err());
        // every pixel opaque, with an alpha channel or a key that matches none
        for file in [
            png_of(Rgba, &[1, 2, 3, 255, 4, 5, 6, 255], None),
            png_of(RgbColour, &[1, 2, 3, 4, 5, 6], Some(&[0, 9, 0, 9, 0, 9])),
            png_of(RgbColour, &[1, 2, 3, 4, 5, 6], None),
        ] {
            assert_eq!(decode_opaque(&file).unwrap().data, [1, 2, 3, 4, 5, 6]);
        }
        assert_eq!(
            decode_opaque(&fixture("great-wave.jpg")),
            decode(&fixture("great-wave.jpg"))
        );
    }

    #[test]
    fn an_original_at_the_limit_is_read() {
        let picture = decode(&grey_png(12_000, 12_500)).unwrap();
        assert_eq!((picture.width, picture.height), (12_000, 12_500));
    }

    #[test]
    fn an_original_too_large_is_refused_before_it_is_decoded() {
        let refused = decode(&png_header(12_000, 12_501));
        assert!(
            matches!(&refused, Err(Error::Decode(why))
                if why.contains("12000 × 12501") && why.contains("150 megapixels")),
            "{refused:?}"
        );
        let too_wide = decode(&png_header(MOST_SIDE + 1, 1));
        assert!(matches!(too_wide, Err(Error::Decode(why)) if why.contains("16385 × 1")));
    }

    #[test]
    fn grey_becomes_rgb() {
        let picture = decode(&grey_png(3, 2)).unwrap();
        assert_eq!((picture.width, picture.height), (3, 2));
        assert_eq!(picture.data, vec![0; 18]);
    }

    /// The pixels zune-jpeg 0.5.17 decodes: strict mode, RGB out, its other options at their defaults.
    fn zune_pixels(file: &[u8]) -> Vec<u8> {
        use zune_jpeg::zune_core::{
            bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions,
        };
        let options = DecoderOptions::default()
            .set_strict_mode(true)
            .jpeg_set_out_colorspace(ColorSpace::RGB);
        zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(file), options)
            .decode()
            .unwrap()
    }

    #[test]
    fn each_jpeg_fixture_decodes_to_zune_jpegs_pixels() {
        // 4:2:0 baseline and progressive, 4:4:4, 4:2:2, grey, Adobe YCCK, restart markers, and a large picture
        for name in [
            "great-wave.jpg",
            "great-wave-progressive.jpg",
            "great-wave-444.jpg",
            "great-wave-422.jpg",
            "great-wave-grey.jpg",
            "great-wave-cmyk.jpg",
            "great-wave-restart.jpg",
            "wheat-field.jpg",
        ] {
            let file = fixture(name);
            assert!(decode(&file).unwrap().data == zune_pixels(&file), "{name}");
        }
    }

    #[test]
    fn a_4_1_1_jpeg_is_refused_with_its_chroma_layout_named() {
        let refused = decode(&fixture("great-wave-411.jpg"));
        assert!(
            matches!(&refused, Err(Error::Decode(why)) if why.starts_with("JPEG: ") && why.contains("chroma")),
            "{refused:?}"
        );
    }
}
