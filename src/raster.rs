//! The two kinds of picture kento works on: colour, three bytes a pixel, and one byte a pixel (grey, an ink's
//! index or a mask).

/// A picture of 8-bit sRGB pixels, a row at a time, three bytes a pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgb {
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// Red, green and blue for each pixel: `width × height × 3` bytes.
    pub data: Vec<u8>,
}

/// A picture of one byte a pixel, a row at a time: grey, an ink's index, or a mask of 0 and 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grey {
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// A byte for each pixel: `width × height` bytes.
    pub data: Vec<u8>,
}

impl Rgb {
    /// A picture of `width` × `height` pixels from its bytes, which must number three a pixel.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Rgb {
        assert_eq!(
            data.len(),
            width as usize * height as usize * 3,
            "an Rgb picture's bytes"
        );
        Rgb {
            width,
            height,
            data,
        }
    }

    /// The pixel at `x`, `y`.
    pub fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = (y as usize * self.width as usize + x as usize) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }
}

impl Grey {
    /// A picture of `width` × `height` pixels from its bytes, which must number one a pixel.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Grey {
        assert_eq!(
            data.len(),
            width as usize * height as usize,
            "a Grey picture's bytes"
        );
        Grey {
            width,
            height,
            data,
        }
    }
}
