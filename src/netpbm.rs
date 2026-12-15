//! Pictures as binary netpbm files: PPM for colour, PGM for one byte a pixel. The header is the shortest the
//! format allows, so the same picture is always the same bytes.

use crate::raster::{Grey, Rgb};

/// A colour picture as a binary PPM (`P6`), 255 its largest value.
pub fn ppm(picture: &Rgb) -> Vec<u8> {
    let header = format!("P6\n{} {}\n255\n", picture.width, picture.height);
    [header.as_bytes(), &picture.data].concat()
}

/// A one-byte picture as a binary PGM (`P5`) whose largest value is `most`: 1 for a mask, the last ink's index
/// for inks, 255 for grey. `most` must be between 1 and 255, and no pixel may exceed it.
pub fn pgm(picture: &Grey, most: u8) -> Vec<u8> {
    assert!(most >= 1, "a PGM's largest value is 1 at least");
    debug_assert!(
        picture.data.iter().all(|&v| v <= most),
        "a pixel over the PGM's largest value"
    );
    let header = format!("P5\n{} {}\n{most}\n", picture.width, picture.height);
    [header.as_bytes(), &picture.data].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ppm_is_its_header_then_its_bytes() {
        let picture = Rgb::new(2, 1, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(ppm(&picture), b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06");
    }

    #[test]
    fn a_pgm_names_its_largest_value() {
        let mask = Grey::new(3, 1, vec![0, 1, 0]);
        assert_eq!(pgm(&mask, 1), b"P5\n3 1\n1\n\x00\x01\x00");
    }
}
