//! The original as the flat picture: its region cropped out, then what a photograph did to it undone.

use crate::error::Error;
use crate::raster::Rgb;
use crate::settings::Rectify;

/// The flat picture inside the original. So far only a region is cropped out; the settings that undo a
/// photograph (`corners`, `levelled`, `saturation`) are refused until kento does them.
pub fn rectified(original: &Rgb, how: &Rectify) -> Result<Rgb, Error> {
    if how.corners.is_some() {
        return Err(Error::NotYet("rectify.corners"));
    }
    if how.levelled.is_some() {
        return Err(Error::NotYet("rectify.levelled"));
    }
    if how.saturation != 100.0 {
        return Err(Error::NotYet("rectify.saturation other than 100"));
    }
    match how.region {
        Some(region) => cropped(original, region),
        None => Ok(original.clone()),
    }
}

/// The part of `picture` from `x0`, `y0` up to but not including `x1`, `y1`, which must lie inside it.
pub fn cropped(picture: &Rgb, [x0, y0, x1, y1]: [u32; 4]) -> Result<Rgb, Error> {
    if x0 >= x1 || y0 >= y1 || x1 > picture.width || y1 > picture.height {
        return Err(Error::Settings(format!(
            "the region {:?} isn't inside the original, which is {} × {}",
            [x0, y0, x1, y1],
            picture.width,
            picture.height
        )));
    }
    let row = picture.width as usize * 3;
    let (left, right) = (x0 as usize * 3, x1 as usize * 3);
    let data = (y0 as usize..y1 as usize)
        .flat_map(|y| &picture.data[y * row + left..y * row + right])
        .copied()
        .collect();
    Ok(Rgb::new(x1 - x0, y1 - y0, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose pixel at x, y is (x, y, x + y), so a crop can be checked by its values alone.
    fn numbered(width: u32, height: u32) -> Rgb {
        let data = (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, (x + y) as u8]))
            .collect();
        Rgb::new(width, height, data)
    }

    #[test]
    fn a_crop_keeps_the_pixels_inside_the_region() {
        let crop = cropped(&numbered(5, 4), [1, 2, 4, 4]).unwrap();
        assert_eq!((crop.width, crop.height), (3, 2));
        assert_eq!(crop.at(0, 0), [1, 2, 3]);
        assert_eq!(crop.at(2, 1), [3, 3, 6]);
    }

    #[test]
    fn the_whole_picture_is_a_region() {
        let picture = numbered(5, 4);
        assert_eq!(cropped(&picture, [0, 0, 5, 4]).unwrap(), picture);
    }

    #[test]
    fn a_region_beyond_the_picture_is_refused() {
        let refused = cropped(&numbered(5, 4), [0, 0, 6, 4]);
        assert!(
            matches!(refused, Err(Error::Settings(why)) if why.contains("isn't inside the original"))
        );
    }

    #[test]
    fn no_region_is_the_whole_original() {
        let picture = numbered(5, 4);
        assert_eq!(rectified(&picture, &Rectify::default()).unwrap(), picture);
    }

    #[test]
    fn what_a_photograph_did_is_not_undone_yet() {
        let levelled = Rectify {
            levelled: Some([2.0, 98.0]),
            ..Rectify::default()
        };
        assert_eq!(
            rectified(&numbered(5, 4), &levelled),
            Err(Error::NotYet("rectify.levelled"))
        );
    }
}
