//! Starter settings for an original (`kento init`, and `kento trace` without a settings file): the frame from the
//! picture's size, the inks from a survey of it, nearest inks found in Oklab, and the blocks and curves the browser
//! page starts from. The page asks the crate for them, so it and the command line start alike. Every size is worked
//! out in integers, and the survey is the same on every platform, so the settings are the same bytes everywhere.

use serde::Serialize;

use crate::error::Error;
use crate::survey::{MOST_COLOURS, Survey};

/// The frame's longest side at most: an original larger than this is traced at this size, its shape kept.
pub const LONGEST: u32 = 1600;
/// The inks a starter has when none are asked for: the paper and three more.
pub const INKS: u32 = 4;
/// The widest the survey that picks the inks is made at.
const SURVEY_WIDTH: u32 = 400;
/// The widest the ink grid is.
const BLOCKS_WIDTH: u32 = 300;

/// `side` × `to` / `from`, rounded half up, and at least 1. `side` is at most `u32::MAX` and `to` at most `LONGEST`, so
/// the product fits a `u64` many times over.
fn scaled(side: u32, to: u32, from: u32) -> u32 {
    let (side, to, from) = (u64::from(side), u64::from(to), u64::from(from));
    let rounded = (2 * side * to + from) / (2 * from);
    u32::try_from(rounded).expect("at most `side`").max(1)
}

/// The frame of an original `width` × `height`: its own size, or with its longest side `LONGEST` and the other
/// scaled to keep its shape.
pub(crate) fn frame(width: u32, height: u32) -> [u32; 2] {
    let longest = width.max(height);
    if longest <= LONGEST {
        return [width, height];
    }
    [
        scaled(width, LONGEST, longest),
        scaled(height, LONGEST, longest),
    ]
}

/// A size at most `most` wide, in the frame's shape: the frame's width if it is narrower.
fn shaped(frame: [u32; 2], most: u32) -> [u32; 2] {
    let width = frame[0].min(most);
    [width, scaled(frame[1], width, frame[0])]
}

/// The size the survey that picks a starter's inks is made at: at most 400 pixels wide, in the frame's shape.
pub(crate) fn survey_size(frame: [u32; 2]) -> [u32; 2] {
    shaped(frame, SURVEY_WIDTH)
}

/// Refuses a count of inks outside 2 to `survey::MOST_COLOURS`, before any picture is read.
///
/// # Errors
///
/// `Error::Asked` if it is.
pub fn counted(inks: u32) -> Result<(), Error> {
    if !(2..=MOST_COLOURS).contains(&inks) {
        return Err(Error::Asked(format!(
            "the inks asked for are {inks}: they must be 2 to {MOST_COLOURS}"
        )));
    }
    Ok(())
}

/// A starter's inks and their names, in the order they are laid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Inks {
    /// The inks, `#RRGGBB`: the survey's colours, lightest first, the first the paper.
    pub inks: Vec<String>,
    /// `paper`, then `ink-1`, `ink-2` and on.
    pub names: Vec<String>,
}

/// The survey's colours as inks, lightest first as the survey lists them, so the lightest is the paper. Each ink's
/// layer covers every ink laid after it, so where two inks meet, the edges of the layers between them fall there
/// too and their anti-aliasing blends those inks into the edge. Laid by lightness, those inks lie between the two
/// in tone; laid by how common they are, a dark ink between two light ones darkens the edge where they meet.
/// Refused if the survey found fewer than two.
pub(crate) fn chosen(found: &Survey) -> Result<Inks, Error> {
    if found.colours.len() < 2 {
        return Err(Error::Asked(
            "the picture has fewer than two colours to trace".into(),
        ));
    }
    let colours = &found.colours;
    let names = (0..colours.len())
        .map(|i| match i {
            0 => "paper".to_string(),
            _ => format!("ink-{i}"),
        })
        .collect();
    Ok(Inks {
        inks: colours.iter().map(|c| c.colour.clone()).collect(),
        names,
    })
}

/// The colour space a starter finds each pixel's nearest ink in: why Oklab is under "Starter settings" in
/// `docs/architecture.md`.
const SPACE: &str = "Oklab";

/// The starter settings' JSON, its keys in the order the page writes them.
#[derive(Serialize)]
struct Starter<'a> {
    version: u32,
    frame: [u32; 2],
    inks: &'a [String],
    space: &'static str,
    names: &'a [String],
    blocks: Blocks,
    curves: Curves,
}

#[derive(Serialize)]
struct Blocks {
    width: u32,
    height: u32,
    median: u32,
    mode: u32,
}

#[derive(Serialize)]
struct Curves {
    grid: u32,
    tolerance: f64,
    min_area: u32,
}

/// The starter settings for `frame` and `inks`, as JSON indented by two spaces with a newline at the end: the text
/// the page saves, `JSON.stringify(settings, null, 2)`.
pub(crate) fn text(frame: [u32; 2], inks: &Inks) -> String {
    let [width, height] = shaped(frame, BLOCKS_WIDTH);
    let starter = Starter {
        version: crate::settings::VERSION,
        frame,
        inks: &inks.inks,
        space: SPACE,
        names: &inks.names,
        blocks: Blocks {
            width,
            height,
            median: 3,
            mode: 3,
        },
        curves: Curves {
            grid: 2,
            tolerance: 1.3,
            min_area: 12,
        },
    };
    let mut text = serde_json::to_string_pretty(&starter).expect("strings and numbers serialise");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survey::Counted;

    #[test]
    fn a_frame_keeps_a_small_original_and_scales_a_large_one() {
        assert_eq!(frame(1600, 900), [1600, 900]);
        assert_eq!(frame(900, 1600), [900, 1600]);
        assert_eq!(frame(1, 1), [1, 1]);
        assert_eq!(frame(3200, 1800), [1600, 900]);
        assert_eq!(frame(1601, 1601), [1600, 1600]);
        // 1601 × 1600 / 3200 is 800.5, rounded up; 1599 × 1600 / 3200 is 799.5, rounded up too
        assert_eq!(frame(3200, 1601), [1600, 801]);
        assert_eq!(frame(3200, 1599), [1600, 800]);
        // a side that rounds to nothing is kept at 1
        assert_eq!(frame(16_384, 1), [1600, 1]);
        assert_eq!(frame(1, 16_384), [1, 1600]);
    }

    #[test]
    fn the_survey_and_the_blocks_keep_the_frames_shape() {
        assert_eq!(survey_size([1600, 900]), [400, 225]);
        assert_eq!(survey_size([300, 200]), [300, 200]);
        assert_eq!(survey_size([1, 1600]), [1, 1600]);
        // 400 × 1067 / 1600 is 266.75
        assert_eq!(survey_size([1600, 1067]), [400, 267]);
        assert_eq!(shaped([1600, 1067], BLOCKS_WIDTH), [300, 200]);
        // 300 × 1 / 1600 rounds to nothing, and is kept at 1
        assert_eq!(shaped([1600, 1], BLOCKS_WIDTH), [300, 1]);
    }

    #[test]
    fn a_count_of_inks_is_2_to_256() {
        assert!(counted(1).is_err());
        assert!(counted(2).is_ok());
        assert!(counted(256).is_ok());
        assert!(counted(257).is_err());
    }

    fn survey(colours: &[(&str, u64)]) -> Survey {
        Survey {
            pixels: colours.iter().map(|&(_, n)| n).sum(),
            colours: colours
                .iter()
                .map(|&(colour, pixels)| Counted {
                    colour: colour.into(),
                    pixels,
                })
                .collect(),
        }
    }

    #[test]
    fn the_inks_are_the_surveys_lightest_first_whatever_their_counts() {
        // as the survey lists them, lightest first
        let found = survey(&[
            ("#F0F0F0", 10),
            ("#A0A0A0", 30),
            ("#808080", 10),
            ("#101010", 30),
        ]);
        let inks = chosen(&found).unwrap();
        assert_eq!(inks.inks, ["#F0F0F0", "#A0A0A0", "#808080", "#101010"]);
        assert_eq!(inks.names, ["paper", "ink-1", "ink-2", "ink-3"]);
    }

    #[test]
    fn a_picture_of_one_colour_is_refused() {
        assert!(chosen(&survey(&[("#FFFFFF", 100)])).is_err());
        assert!(chosen(&survey(&[])).is_err());
    }

    #[test]
    fn the_text_is_the_pages_json() {
        let inks = Inks {
            inks: vec!["#F2E8D5".into(), "#1B2A3A".into()],
            names: vec!["paper".into(), "ink-1".into()],
        };
        let expected = r##"{
  "version": 1,
  "frame": [
    1600,
    1067
  ],
  "inks": [
    "#F2E8D5",
    "#1B2A3A"
  ],
  "space": "Oklab",
  "names": [
    "paper",
    "ink-1"
  ],
  "blocks": {
    "width": 300,
    "height": 200,
    "median": 3,
    "mode": 3
  },
  "curves": {
    "grid": 2,
    "tolerance": 1.3,
    "min_area": 12
  }
}
"##;
        let written = text([1600, 1067], &inks);
        assert_eq!(written, expected);
        let read = crate::settings::parse(&written).expect("the starter's settings parse");
        assert_eq!(read.space, crate::settings::Space::Oklab);
    }
}
