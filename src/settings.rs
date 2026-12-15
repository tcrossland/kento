//! What to do to one original: kento's own settings, version 1. Every size is in pixels, and every height is
//! given rather than worked out, so kento rounds nothing the caller has already rounded. A key kento doesn't
//! know is refused, so a misspelt setting can't pass unnoticed.

use serde::Deserialize;

use crate::error::Error;

/// The one version of the settings kento reads.
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Must be `VERSION`.
    pub version: u32,
    /// The size the trace is drawn at, width and height: the units `only`'s boxes are in.
    pub frame: [u32; 2],
    /// The inks, as `#RRGGBB`, in the order they are laid: the first is the paper. A pixel's ink in `blocks.pgm`
    /// is its index here.
    pub inks: Vec<Ink>,
    /// The colour space a pixel's nearest ink is found in.
    #[serde(default)]
    pub space: Space,
    /// How the original becomes the flat picture.
    #[serde(default)]
    pub rectify: Rectify,
    /// How the picture is sorted into inks.
    pub blocks: Blocks,
    /// How the picture is read for the line and the spray; needed by either.
    #[serde(default)]
    pub key: Option<Key>,
    /// The key block's line: the pixels darker than their neighbourhood.
    #[serde(default)]
    pub line: Option<Line>,
    /// The spray: the pixels lighter than their neighbourhood, on some inks only.
    #[serde(default)]
    pub spray: Option<Spray>,
}

/// An ink's colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Ink(pub [u8; 3]);

impl TryFrom<String> for Ink {
    type Error = String;

    fn try_from(given: String) -> Result<Ink, String> {
        let hex = given
            .strip_prefix('#')
            .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| format!("an ink is #RRGGBB, not {given:?}"))?;
        let channel =
            |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).expect("checked hex digits");
        Ok(Ink([channel(0), channel(2), channel(4)]))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Space {
    /// Nearest by distance in sRGB's own values.
    #[default]
    #[serde(rename = "sRGB")]
    Srgb,
    /// Nearest by distance in Oklab.
    Oklab,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rectify {
    /// The part of the original that is the artwork, `[x0, y0, x1, y1]` in its pixels: one sheet of three.
    #[serde(default)]
    pub region: Option<[u32; 4]>,
    /// A photograph taken at an angle: where the picture's corners are, and the size it is pulled square to.
    #[serde(default)]
    pub corners: Option<Corners>,
    /// A photograph through glass: its black and white points, in percent.
    #[serde(default)]
    pub levelled: Option<[f64; 2]>,
    /// The colour brought back up after levelling, in percent; 100 leaves it.
    #[serde(default = "full")]
    pub saturation: f64,
}

fn full() -> f64 {
    100.0
}

impl Default for Rectify {
    fn default() -> Rectify {
        Rectify {
            region: None,
            corners: None,
            levelled: None,
            saturation: full(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corners {
    /// The picture's corners in the original (in its region, if it has one), clockwise from the top left.
    pub points: [[f64; 2]; 4],
    /// The width and height the picture is pulled square to.
    pub size: [u32; 2],
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blocks {
    /// The size the inks are sorted at.
    pub width: u32,
    pub height: u32,
    /// The median window before the inks are mapped, odd; 0 is none.
    pub median: u32,
    /// The mode window after, on the inks, odd; 0 is none.
    pub mode: u32,
    /// Inks kept to boxes: outside them, their pixels go to the nearest ink that isn't so kept. The paper is
    /// never kept to boxes, so one ink is always free.
    #[serde(default)]
    pub only: Vec<Only>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Only {
    /// The ink, by its index in `inks`.
    pub ink: usize,
    /// The boxes it is kept to, `[x0, y0, x1, y1]` in the frame.
    pub boxes: Vec<[f64; 4]>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    /// The size the line and the spray are found at.
    pub width: u32,
    pub height: u32,
    /// A median window before the line is looked for, odd; 0 is none.
    #[serde(default)]
    pub smooth: u32,
    /// The neighbourhood a pixel is compared with, odd.
    pub window: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// How much darker than its neighbourhood a pixel of the line is, in percent of full scale.
    pub threshold: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spray {
    /// How much lighter than its neighbourhood a fleck is, in percent of full scale.
    pub threshold: f64,
    /// The inks a fleck may lie on, by their index in `inks`.
    pub over: Vec<usize>,
}

/// The settings in a JSON text, refused unless every one is valid.
pub fn parse(text: &str) -> Result<Settings, Error> {
    let settings: Settings =
        serde_json::from_str(text).map_err(|e| Error::Settings(e.to_string()))?;
    checked(settings)
}

fn checked(s: Settings) -> Result<Settings, Error> {
    let fail = |why: String| Err(Error::Settings(why));
    if s.version != VERSION {
        return fail(format!(
            "version {} is not read: kento reads version {VERSION}",
            s.version
        ));
    }
    if s.frame.contains(&0) {
        return fail("the frame has no area".into());
    }
    if !(2..=256).contains(&s.inks.len()) {
        return fail(format!(
            "there are {} inks: there must be 2 to 256",
            s.inks.len()
        ));
    }
    let ink = |i: usize, what: &str| {
        if i < s.inks.len() {
            Ok(())
        } else {
            Err(Error::Settings(format!(
                "{what} names ink {i}, and there are {}",
                s.inks.len()
            )))
        }
    };
    let r = &s.rectify;
    if let Some([x0, y0, x1, y1]) = r.region
        && (x0 >= x1 || y0 >= y1)
    {
        return fail(format!("the region {:?} has no area", [x0, y0, x1, y1]));
    }
    if let Some(c) = &r.corners
        && c.size.contains(&0)
    {
        return fail("the corners' size has no area".into());
    }
    if let Some([black, white]) = r.levelled
        && !(0.0 <= black && black < white && white <= 100.0)
    {
        return fail(format!(
            "levelled is {black}% to {white}%: it must rise within 0% to 100%"
        ));
    }
    if r.saturation < 0.0 {
        return fail(format!(
            "saturation is {}%: it can't be negative",
            r.saturation
        ));
    }
    let b = &s.blocks;
    sized("blocks", b.width, b.height)?;
    window("blocks.median", b.median, true)?;
    window("blocks.mode", b.mode, true)?;
    for (n, only) in b.only.iter().enumerate() {
        ink(only.ink, "blocks.only")?;
        if b.only[..n].iter().any(|o| o.ink == only.ink) {
            return fail(format!("blocks.only names ink {} twice", only.ink));
        }
        if only.ink == 0 {
            return fail("blocks.only names the paper, ink 0".into());
        }
    }
    match &s.key {
        Some(k) => {
            sized("key", k.width, k.height)?;
            window("key.smooth", k.smooth, true)?;
            window("key.window", k.window, false)?;
        }
        None if s.line.is_some() || s.spray.is_some() => {
            return fail("a line or a spray needs key".into());
        }
        None => {}
    }
    for (what, threshold) in [
        ("line", s.line.as_ref().map(|l| l.threshold)),
        ("spray", s.spray.as_ref().map(|p| p.threshold)),
    ] {
        if let Some(t) = threshold
            && !(0.0..=100.0).contains(&t)
        {
            return fail(format!("{what}.threshold is {t}%: it must be 0% to 100%"));
        }
    }
    if let Some(spray) = &s.spray {
        for &i in &spray.over {
            ink(i, "spray.over")?;
        }
    }
    Ok(s)
}

fn sized(what: &str, width: u32, height: u32) -> Result<(), Error> {
    if width == 0 || height == 0 {
        return Err(Error::Settings(format!(
            "{what} is {width} × {height}: it has no area"
        )));
    }
    Ok(())
}

fn window(what: &str, size: u32, none_allowed: bool) -> Result<(), Error> {
    match size {
        0 if none_allowed => Ok(()),
        n if n % 2 == 1 => Ok(()),
        n => Err(Error::Settings(format!(
            "{what} is {n}: a window is odd{}",
            if none_allowed { ", or 0 for none" } else { "" }
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAST: &str = r##"{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A"],
                             "blocks": {"width": 300, "height": 200, "median": 7, "mode": 7}}"##;

    fn with(change: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut v: serde_json::Value = serde_json::from_str(LEAST).unwrap();
        change(&mut v);
        v.to_string()
    }

    fn refused(text: &str) -> String {
        match parse(text) {
            Err(Error::Settings(why)) => why,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn the_least_settings_are_read_with_defaults() {
        let s = parse(LEAST).unwrap();
        assert_eq!(s.inks, [Ink([0xF7, 0xE8, 0xD0]), Ink([0x1B, 0x2A, 0x4A])]);
        assert_eq!(s.space, Space::Srgb);
        assert_eq!(s.rectify, Rectify::default());
        assert_eq!(s.rectify.saturation, 100.0);
        assert!(s.key.is_none() && s.line.is_none() && s.spray.is_none());
    }

    #[test]
    fn every_part_is_read() {
        let text = with(|v| {
            v["space"] = "Oklab".into();
            v["rectify"] = serde_json::json!({"region": [10, 20, 610, 420], "levelled": [2, 98], "saturation": 120,
                                              "corners": {"points": [[0, 0], [5, 0], [5, 5], [0, 5]], "size": [600, 400]}});
            v["blocks"]["only"] = serde_json::json!([{"ink": 1, "boxes": [[0, 0, 100, 50.5]]}]);
            v["inks"] = serde_json::json!(["#ffffff", "#000000", "#808080"]);
            v["key"] = serde_json::json!({"width": 600, "height": 400, "smooth": 3, "window": 25});
            v["line"] = serde_json::json!({"threshold": 9});
            v["spray"] = serde_json::json!({"threshold": 9.5, "over": [2]});
        });
        let s = parse(&text).unwrap();
        assert_eq!(s.space, Space::Oklab);
        assert_eq!(s.rectify.region, Some([10, 20, 610, 420]));
        assert_eq!(s.rectify.corners.as_ref().unwrap().size, [600, 400]);
        assert_eq!(s.blocks.only[0].boxes[0][3], 50.5);
        assert_eq!(s.key.as_ref().unwrap().smooth, 3);
        assert_eq!(s.spray.as_ref().unwrap().over, [2]);
    }

    #[test]
    fn an_unknown_key_is_refused() {
        assert!(refused(&with(|v| v["median"] = 7.into())).contains("unknown field `median`"));
        assert!(
            refused(&with(|v| v["blocks"]["meadian"] = 7.into()))
                .contains("unknown field `meadian`")
        );
    }

    #[test]
    fn another_version_is_refused() {
        assert!(refused(&with(|v| v["version"] = 2.into())).contains("version 2"));
    }

    #[test]
    fn an_ink_must_be_six_hex_digits() {
        assert!(refused(&with(|v| v["inks"][1] = "#12345".into())).contains("#RRGGBB"));
        assert!(refused(&with(|v| v["inks"][1] = "1B2A4A".into())).contains("#RRGGBB"));
        assert!(refused(&with(|v| v["inks"][1] = "#1B2A4G".into())).contains("#RRGGBB"));
    }

    #[test]
    fn one_ink_is_too_few() {
        assert!(
            refused(&with(|v| v["inks"] = serde_json::json!(["#FFFFFF"]))).contains("2 to 256")
        );
    }

    #[test]
    fn a_window_is_odd_or_none() {
        assert!(
            refused(&with(|v| v["blocks"]["median"] = 6.into())).contains("blocks.median is 6")
        );
        assert!(parse(&with(|v| v["blocks"]["median"] = 0.into())).is_ok());
        let no_window =
            with(|v| v["key"] = serde_json::json!({"width": 60, "height": 40, "window": 0}));
        assert!(refused(&no_window).contains("key.window is 0: a window is odd"));
    }

    #[test]
    fn a_line_needs_key() {
        assert!(
            refused(&with(|v| v["line"] = serde_json::json!({"threshold": 9})))
                .contains("needs key")
        );
    }

    #[test]
    fn an_ink_named_must_exist() {
        let text = with(|v| {
            v["key"] = serde_json::json!({"width": 60, "height": 40, "window": 5});
            v["spray"] = serde_json::json!({"threshold": 9, "over": [2]});
        });
        assert!(refused(&text).contains("spray.over names ink 2"));
    }

    #[test]
    fn only_may_keep_every_ink_but_the_paper() {
        let text = with(|v| v["blocks"]["only"] = serde_json::json!([{"ink": 1, "boxes": []}]));
        assert_eq!(parse(&text).unwrap().blocks.only[0].ink, 1);
    }

    #[test]
    fn only_is_never_the_paper() {
        let text = with(|v| v["blocks"]["only"] = serde_json::json!([{"ink": 0, "boxes": []}]));
        assert!(refused(&text).contains("names the paper"));
    }

    #[test]
    fn a_region_has_area() {
        let text = with(|v| v["rectify"] = serde_json::json!({"region": [10, 0, 10, 50]}));
        assert!(refused(&text).contains("has no area"));
    }

    #[test]
    fn levels_rise() {
        let text = with(|v| v["rectify"] = serde_json::json!({"levelled": [60, 40]}));
        assert!(refused(&text).contains("must rise"));
    }
}
