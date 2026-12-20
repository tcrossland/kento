//! The two kinds of picture kento works on: colour, three bytes a pixel, and one byte a pixel (grey, an ink's
//! index or a mask). A picture's bytes always number its pixels times its bytes a pixel: [`Rgb::new`] and
//! [`Grey::new`] refuse any other count, and the fields can't be changed from outside the crate.

use crate::error::Error;

/// A picture of 8-bit sRGB pixels, a row at a time, three bytes a pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgb {
    /// Its width in pixels.
    pub(crate) width: u32,
    /// Its height in pixels.
    pub(crate) height: u32,
    /// Red, green and blue for each pixel: `width × height × 3` bytes.
    pub(crate) data: Vec<u8>,
}

/// A picture of one byte a pixel, a row at a time: grey, an ink's index, or a mask of 0 and 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grey {
    /// Its width in pixels.
    pub(crate) width: u32,
    /// Its height in pixels.
    pub(crate) height: u32,
    /// A byte for each pixel: `width × height` bytes.
    pub(crate) data: Vec<u8>,
}

/// Refuses `bytes` unless they number `width × height × per` exactly.
fn counted(what: &str, width: u32, height: u32, per: u64, bytes: usize) -> Result<(), Error> {
    // a u128 holds the largest product, (2^32)^2 × 3
    let wanted = u128::from(width) * u128::from(height) * u128::from(per);
    if bytes as u128 != wanted {
        return Err(Error::Asked(format!(
            "{what} of {width} × {height} has {bytes} bytes: it must have {wanted}"
        )));
    }
    Ok(())
}

impl Rgb {
    /// A picture of `width` × `height` pixels from its bytes, three a pixel.
    ///
    /// # Errors
    ///
    /// `Error::Asked` unless the bytes number `width × height × 3`.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Rgb, Error> {
        counted("an Rgb picture", width, height, 3, data.len())?;
        Ok(Rgb {
            width,
            height,
            data,
        })
    }

    /// `new` for bytes the crate has counted itself.
    pub(crate) fn of(width: u32, height: u32, data: Vec<u8>) -> Rgb {
        assert_eq!(
            data.len() as u64,
            u64::from(width) * u64::from(height) * 3,
            "an Rgb picture's bytes"
        );
        Rgb {
            width,
            height,
            data,
        }
    }

    /// Its width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Its height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Red, green and blue for each pixel, a row at a time: `width × height × 3` bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Its bytes, as `data` gives them, without a copy.
    pub fn into_data(self) -> Vec<u8> {
        self.data
    }

    /// The pixel at `x`, `y`, which must be in the picture.
    pub(crate) fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = (y as usize * self.width as usize + x as usize) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }
}

impl Grey {
    /// A picture of `width` × `height` pixels from its bytes, one a pixel.
    ///
    /// # Errors
    ///
    /// `Error::Asked` unless the bytes number `width × height`.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Grey, Error> {
        counted("a Grey picture", width, height, 1, data.len())?;
        Ok(Grey {
            width,
            height,
            data,
        })
    }

    /// `new` for bytes the crate has counted itself.
    pub(crate) fn of(width: u32, height: u32, data: Vec<u8>) -> Grey {
        assert_eq!(
            data.len() as u64,
            u64::from(width) * u64::from(height),
            "a Grey picture's bytes"
        );
        Grey {
            width,
            height,
            data,
        }
    }

    /// Its width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Its height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// A byte for each pixel, a row at a time: `width × height` bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Its bytes, as `data` gives them, without a copy.
    pub fn into_data(self) -> Vec<u8> {
        self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_refused_unless_its_bytes_number_its_pixels() {
        assert!(Rgb::new(2, 1, vec![0; 6]).is_ok());
        assert!(Grey::new(2, 1, vec![0; 2]).is_ok());
        assert_eq!(
            Rgb::new(2, 1, vec![0; 5]).unwrap_err(),
            Error::Asked("an Rgb picture of 2 × 1 has 5 bytes: it must have 6".into())
        );
        assert!(Grey::new(2, 1, vec![0; 3]).is_err());
        // a count past what a 32-bit usize holds is refused, not wrapped
        assert!(Rgb::new(u32::MAX, u32::MAX, Vec::new()).is_err());
        assert!(Grey::new(0, 5, Vec::new()).is_ok());
    }
}
