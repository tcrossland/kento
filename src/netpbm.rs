//! Pictures as binary netpbm files: PPM for colour, PGM for one byte a pixel. The header is the shortest the
//! format allows, so the same picture is always the same bytes. A PGM is read back too, as the curve stage's
//! grids: from any program, so nothing about it is trusted.

use crate::error::Error;
use crate::raster::{Grey, Rgb};
use crate::settings::MOST_SIZE_PIXELS;

/// The longest PGM read: the largest grid the settings allow, with room for a header that carries comments.
pub const MOST_GRID_BYTES: u64 = MOST_SIZE_PIXELS + 1024;

/// A colour picture as a binary PPM (`P6`), 255 its largest value.
pub fn ppm(picture: &Rgb) -> Vec<u8> {
    let header = format!("P6\n{} {}\n255\n", picture.width, picture.height);
    [header.as_bytes(), &picture.data].concat()
}

/// A one-byte picture as a binary PGM (`P5`) whose largest value is `most`: 1 for a mask, the last ink's index
/// for inks, 255 for grey.
///
/// # Errors
///
/// `Error::Asked` if `most` is 0, or a pixel is over it.
pub fn pgm(picture: &Grey, most: u8) -> Result<Vec<u8>, Error> {
    if most == 0 {
        return Err(Error::Asked(
            "a PGM's largest value must be 1 at least".into(),
        ));
    }
    if let Some(over) = picture.data.iter().find(|&&v| v > most) {
        return Err(Error::Asked(format!(
            "a pixel is {over}, over the PGM's largest value, {most}"
        )));
    }
    Ok(pgm_of(picture, most))
}

/// `pgm` for a picture the crate made, whose pixels are known to be at most `most`, from 1 to 255.
pub(crate) fn pgm_of(picture: &Grey, most: u8) -> Vec<u8> {
    assert!(most >= 1, "a PGM's largest value is 1 at least");
    debug_assert!(
        picture.data.iter().all(|&v| v <= most),
        "a pixel over the PGM's largest value"
    );
    let header = format!("P5\n{} {}\n{most}\n", picture.width, picture.height);
    [header.as_bytes(), &picture.data].concat()
}

/// A binary PGM (`P5`) of one byte a pixel as its picture and its largest value. `name` is the file's, for the
/// message. Refused if it is too long, isn't such a PGM, has no area, is cut short, has bytes after its pixels,
/// or holds a pixel over the largest value it gives. The bytes are taken and become the picture's, less their
/// header, so a grid is held once.
///
/// # Errors
///
/// `Error::Grid` for each refusal above, naming the file.
pub fn read_pgm(name: &str, mut bytes: Vec<u8>) -> Result<(Grey, u8), Error> {
    let fail = |why: String| Err(Error::Grid(format!("{name}: {why}")));
    if bytes.len() as u64 > MOST_GRID_BYTES {
        return fail(format!("it is over {MOST_GRID_BYTES} bytes"));
    }
    if !bytes.starts_with(b"P5") {
        return fail("it isn't a binary PGM (P5)".into());
    }
    let mut at = 2;
    let mut number = |what: &str| -> Result<u32, Error> {
        // white space, and comments that run to the end of their line, come before each number
        let before = at;
        loop {
            match bytes.get(at) {
                Some(b) if b.is_ascii_whitespace() => at += 1,
                Some(b'#') => {
                    while bytes.get(at).is_some_and(|&b| b != b'\n') {
                        at += 1;
                    }
                }
                _ => break,
            }
        }
        let start = at;
        let mut value: u32 = 0;
        while let Some(digit) = bytes.get(at).filter(|b| b.is_ascii_digit()) {
            value = value
                .checked_mul(10)
                .and_then(|v| v.checked_add(u32::from(digit - b'0')))
                .ok_or_else(|| Error::Grid(format!("{name}: its {what} is too large a number")))?;
            at += 1;
        }
        if at == start || start == before {
            return Err(Error::Grid(format!(
                "{name}: its header has no {what} where one belongs"
            )));
        }
        Ok(value)
    };
    let width = number("width")?;
    let height = number("height")?;
    let most = number("largest value")?;
    // one byte of white space ends the header, and the pixels follow it at once
    if !bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
        return fail("its header doesn't end before its pixels".into());
    }
    let header = at + 1;
    let data = &bytes[header..];
    if width == 0 || height == 0 {
        return fail(format!("it is {width} × {height}: it has no area"));
    }
    let most = match u8::try_from(most) {
        Ok(byte) if byte > 0 => byte,
        _ => {
            return fail(format!(
                "its largest value is {most}: a grid's is 1 to 255, a byte a pixel"
            ));
        }
    };
    let pixels = u64::from(width) * u64::from(height);
    if (data.len() as u64) < pixels {
        return fail(format!(
            "it is cut short: {width} × {height} is {pixels} pixels, and it holds {}",
            data.len()
        ));
    }
    if data.len() as u64 > pixels {
        return fail(format!(
            "it holds {} bytes after its {pixels} pixels",
            data.len() as u64 - pixels
        ));
    }
    if let Some(over) = data.iter().find(|&&v| v > most) {
        return fail(format!(
            "it holds a pixel of {over}, over its largest value, {most}"
        ));
    }
    bytes.drain(..header);
    Ok((Grey::of(width, height, bytes), most))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(bytes: &[u8]) -> String {
        match read_pgm("grid.pgm", bytes.to_vec()) {
            Err(Error::Grid(why)) => why,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_pgm_written_is_read_back() {
        let inks = Grey::of(3, 2, vec![0, 1, 2, 2, 1, 0]);
        assert_eq!(read_pgm("grid.pgm", pgm(&inks, 2).unwrap()), Ok((inks, 2)));
    }

    #[test]
    fn a_header_may_have_comments_and_any_white_space() {
        let read = read_pgm(
            "grid.pgm",
            b"P5 # made elsewhere\n# twice\n2\t1\r\n255\n\x00\xff".to_vec(),
        );
        assert_eq!(read, Ok((Grey::of(2, 1, vec![0, 255]), 255)));
        // the byte after the largest value ends the header, so a pixel that is white space is a pixel
        let read = read_pgm("grid.pgm", b"P5\n2 1\n32\n\x20\x0a".to_vec());
        assert_eq!(read, Ok((Grey::of(2, 1, vec![32, 10]), 32)));
    }

    #[test]
    fn what_is_no_pgm_of_bytes_is_refused() {
        assert!(refused(b"P6\n1 1\n255\n\x00\x00\x00").contains("grid.pgm: it isn't a binary PGM"));
        assert!(refused(b"").contains("isn't a binary PGM"));
        assert!(refused(b"P2\n1 1\n1\n0\n").contains("isn't a binary PGM"));
        assert!(refused(b"P5").contains("no width"));
        assert!(refused(b"P52 1\n1\n\x00\x00").contains("no width"));
        assert!(refused(b"P5\n2\n").contains("no height"));
        assert!(refused(b"P5\n2 x\n1\n").contains("no height"));
        assert!(refused(b"P5\n2 1\n").contains("no largest value"));
        assert!(refused(b"P5\n2 1\n1").contains("doesn't end before its pixels"));
        assert!(refused(b"P5\n99999999999 1\n1\n").contains("its width is too large a number"));
        assert!(refused(b"P5\n0 1\n1\n").contains("0 × 1: it has no area"));
        assert!(refused(b"P5\n1 1\n0\n\x00").contains("largest value is 0"));
        assert!(refused(b"P5\n1 1\n65535\n\x00\x00").contains("largest value is 65535"));
    }

    #[test]
    fn a_pgm_holds_its_pixels_and_no_more() {
        assert!(
            refused(b"P5\n2 2\n1\n\x00\x01\x00")
                .contains("cut short: 2 × 2 is 4 pixels, and it holds 3")
        );
        assert!(refused(b"P5\n2 1\n1\n\x00\x01\x00").contains("1 bytes after its 2 pixels"));
        // a size far past the bytes given is refused by arithmetic, with nothing allocated
        assert!(refused(b"P5\n4000000000 4000000000\n1\n\x00").contains("cut short"));
    }

    #[test]
    fn a_pixel_over_the_largest_value_is_refused() {
        assert!(
            refused(b"P5\n2 1\n1\n\x00\x02").contains("a pixel of 2, over its largest value, 1")
        );
    }

    #[test]
    fn a_file_over_the_longest_grid_is_refused() {
        let long = vec![0u8; MOST_GRID_BYTES as usize + 1];
        assert!(refused(&long).contains("it is over 100001024 bytes"));
    }

    #[test]
    fn a_ppm_is_its_header_then_its_bytes() {
        let picture = Rgb::of(2, 1, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(ppm(&picture), b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06");
    }

    #[test]
    fn a_pgm_names_its_largest_value() {
        let mask = Grey::of(3, 1, vec![0, 1, 0]);
        assert_eq!(pgm(&mask, 1).unwrap(), b"P5\n3 1\n1\n\x00\x01\x00");
    }

    #[test]
    fn a_pgm_is_refused_for_a_largest_value_of_0_or_a_pixel_over_it() {
        let mask = Grey::of(3, 1, vec![0, 2, 0]);
        assert_eq!(
            pgm(&mask, 1).unwrap_err(),
            Error::Asked("a pixel is 2, over the PGM's largest value, 1".into())
        );
        assert!(pgm(&Grey::of(1, 1, vec![0]), 0).is_err());
        assert!(pgm(&mask, 2).is_ok());
    }
}
