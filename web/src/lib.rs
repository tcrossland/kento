//! kento's library for a browser page, through wasm-bindgen (ADR 0004). Each binding takes an original, grids or
//! traces as bytes and the settings as JSON text, calls the library as the command line does, and gives back what
//! the command line would write: the bytes of its output, the files of its folder and the line it prints. The stage
//! test holds them to the same hashes as the native build, through `test/kento.mjs`. A refusal is thrown as the line
//! of JSON `--errors json` writes. `checked` only checks settings, and `starter_inks` gives the inks `starter` would
//! pick for settings already made: the two bindings that are no command.
//!
//! The fit is never timed: `std::time::Instant` has no clock on `wasm32-unknown-unknown`, so `--work` has no binding.

use kento::draw::Picture;
use kento::{Choice, Error, File, Settings, Stages};
use wasm_bindgen::prelude::*;

/// What a binding made, as the command line would write it.
#[wasm_bindgen]
pub struct Made {
    out: Option<Vec<u8>>,
    files: Vec<File>,
    line: Option<String>,
}

#[wasm_bindgen]
impl Made {
    /// The bytes the command line writes to `-o`, if it writes any.
    pub fn out(&self) -> Option<Vec<u8>> {
        self.out.clone()
    }

    /// How many files it writes to a folder: the grids of `pixels`, or the stages.
    pub fn count(&self) -> usize {
        self.files.len()
    }

    /// The name of the file at `at`, in the order they are written.
    pub fn name(&self, at: usize) -> Option<String> {
        self.files.get(at).map(|(name, _)| name.clone())
    }

    /// The bytes of the file at `at`.
    pub fn bytes(&self, at: usize) -> Option<Vec<u8>> {
        self.files.get(at).map(|(_, bytes)| bytes.clone())
    }

    /// The line of JSON the command line prints, without its newline, if it prints one.
    pub fn line(&self) -> Option<String> {
        self.line.clone()
    }
}

impl Made {
    fn written(bytes: impl Into<Vec<u8>>) -> Made {
        Made {
            out: Some(bytes.into()),
            files: Vec::new(),
            line: None,
        }
    }

    fn printed(line: String) -> Made {
        Made {
            out: None,
            files: Vec::new(),
            line: Some(line),
        }
    }
}

/// The grids the curve stage is given, by name, as `pixels` names them.
#[wasm_bindgen]
#[derive(Default)]
pub struct Grids {
    files: Vec<File>,
}

#[wasm_bindgen]
impl Grids {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Grids {
        Grids::default()
    }

    /// Gives the grid `name`, such as `blocks.pgm`; a later one of the same name replaces it.
    pub fn add(&mut self, name: String, bytes: Vec<u8>) {
        self.files.retain(|(n, _)| *n != name);
        self.files.push((name, bytes));
    }
}

impl Grids {
    /// The grid `name`, as the curve stage asks for it.
    fn grid(&self, name: &str) -> Result<Vec<u8>, Error> {
        match self.files.iter().find(|(n, _)| n == name) {
            Some((_, bytes)) => Ok(bytes.clone()),
            None => Err(Error::Grid(format!("{name}: not given"))),
        }
    }
}

/// A refusal as JavaScript is given it: the line `--errors json` writes.
fn refused(error: Error) -> JsValue {
    JsValue::from_str(&error.json())
}

/// The settings in `text`, held to the size of a settings file.
fn settings(text: &str) -> Result<Settings, Error> {
    kento::settings::within_file(text.len() as u64)?;
    kento::settings::parse(text)
}

/// A size given as a width and a height, both or neither.
fn size(width: Option<u32>, height: Option<u32>) -> Result<Option<[u32; 2]>, Error> {
    match (width, height) {
        (Some(w), Some(h)) => Ok(Some([w, h])),
        (None, None) => Ok(None),
        _ => Err(Error::Asked("a size needs a width and a height".into())),
    }
}

/// `kento pixels`: the grids, and every stage if `stages`, as the files it writes to its folder.
#[wasm_bindgen]
pub fn pixels(settings_text: &str, original: Vec<u8>, stages: bool) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        kento::sortable(&settings)?;
        let keep = if stages {
            Stages::Kept
        } else {
            Stages::Skipped
        };
        let made = kento::pixels(original, &settings, keep)?;
        Ok(Made {
            out: None,
            files: made.files().into_iter().chain(made.stages).collect(),
            line: None,
        })
    };
    run().map_err(refused)
}

/// `kento curves`: the trace, and every stage if `stages`, as the files it writes to its stages folder.
#[wasm_bindgen]
pub fn curves(settings_text: &str, grids: &Grids, stages: bool) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        let keep = if stages {
            Stages::Kept
        } else {
            Stages::Skipped
        };
        let made = kento::curves(&settings, |name| grids.grid(name), keep, false)?;
        Ok(Made {
            out: Some(made.trace.to_json().into_bytes()),
            files: made.stages,
            line: None,
        })
    };
    run().map_err(refused)
}

/// `kento curves --budget --finest`: the finest trace within `budget` bytes, and how much coarser it is.
#[wasm_bindgen]
pub fn search(
    settings_text: &str,
    grids: &Grids,
    budget: u64,
    finest: f64,
) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        let found = kento::search(&settings, |name| grids.grid(name), budget, finest)?;
        Ok(Made {
            out: Some(found.trace.to_json().into_bytes()),
            files: Vec::new(),
            line: Some(serde_json::json!({ "by": found.by }).to_string()),
        })
    };
    run().map_err(refused)
}

/// `kento init`: starter settings for the original, with `inks` inks, as the JSON text it writes.
#[wasm_bindgen]
pub fn starter(original: Vec<u8>, inks: u32) -> Result<Made, JsValue> {
    kento::starter(&original, inks)
        .map(Made::written)
        .map_err(refused)
}

/// The inks and their names `starter` would pick, `inks` of them, for settings already made: surveyed at the
/// starter's size for their frame, rectified as they say. Printed as a line of JSON, `{"inks":[…],"names":[…]}`.
#[wasm_bindgen]
pub fn starter_inks(settings_text: &str, original: Vec<u8>, inks: u32) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        Ok(Made::printed(json(&kento::starter_inks(
            original, &settings, inks,
        )?)))
    };
    run().map_err(refused)
}

/// `kento trace`: both stages, the grids never written.
#[wasm_bindgen]
pub fn trace(settings_text: &str, original: Vec<u8>) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        kento::traceable(&settings)?;
        kento::sortable(&settings)?;
        Ok(Made::written(kento::trace(original, &settings)?.to_json()))
    };
    run().map_err(refused)
}

/// The settings checked as `kento trace` checks them before it reads a picture, so the page refuses a settings file
/// it is given, with what is wrong, before it takes it. The crate's one binding that is no command.
#[wasm_bindgen]
pub fn checked(settings_text: &str) -> Result<(), JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        kento::traceable(&settings)?;
        kento::sortable(&settings)?;
        Ok(())
    };
    run().map_err(refused)
}

/// `kento decode`: the original's own pixels, as a PPM.
#[wasm_bindgen]
pub fn decode(original: Vec<u8>) -> Result<Made, JsValue> {
    let run = || {
        let made = kento::decode::decode(&original)?;
        Ok(Made::written(kento::netpbm::ppm(&made)))
    };
    run().map_err(refused)
}

/// `kento rectify`: the original rectified at `width` × `height`, or the frame, as a PPM.
#[wasm_bindgen]
pub fn rectify(
    settings_text: &str,
    original: Vec<u8>,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        let size = size(width, height)?;
        kento::picture_size(&settings, size)?;
        let made = kento::picture(original, &settings, size)?;
        Ok(Made::written(kento::netpbm::ppm(&made)))
    };
    run().map_err(refused)
}

/// `kento draw`: the trace drawn as a PPM, or one layer's coverage as a PGM with `mask`.
#[wasm_bindgen]
pub fn draw(
    trace: &[u8],
    width: Option<u32>,
    height: Option<u32>,
    mask: Option<String>,
) -> Result<Made, JsValue> {
    let run = || {
        let bytes = match kento::draw::drawn_json(trace, size(width, height)?, mask.as_deref())? {
            Picture::Colour(rgb) => kento::netpbm::ppm(&rgb),
            Picture::Mask(grey) => kento::netpbm::pgm(&grey, 255)?,
            _ => Err(Error::Asked(
                "the trace was drawn as a kind of picture the page can't show".into(),
            ))?,
        };
        Ok(Made::written(bytes))
    };
    run().map_err(refused)
}

/// `kento compare`: the first trace faded where the second draws the same, marked where not, as a PPM, and the
/// pixels that differ.
#[wasm_bindgen]
pub fn compare(
    a: &[u8],
    b: &[u8],
    width: Option<u32>,
    height: Option<u32>,
) -> Result<Made, JsValue> {
    let run = || {
        let compared = kento::draw::compare(a, b, size(width, height)?)?;
        Ok(Made {
            out: Some(kento::netpbm::ppm(&compared.picture)),
            files: Vec::new(),
            line: Some(compared.line()),
        })
    };
    run().map_err(refused)
}

/// `kento svg`: the trace as a standalone SVG.
#[wasm_bindgen]
pub fn svg(trace: &[u8]) -> Result<Made, JsValue> {
    kento::svg::svg_json(trace)
        .map(Made::written)
        .map_err(refused)
}

/// `kento score`: a trace scored against its original, with the original's `line` mask if given and the difference
/// picture as a PGM if `diff`; or without a trace, the ink grid against its picture.
#[wasm_bindgen]
pub fn score(
    settings_text: &str,
    original: Vec<u8>,
    trace: Option<Vec<u8>>,
    line: Option<Vec<u8>>,
    diff: bool,
) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        // the command line's refusals, so a line or a diff is never dropped unseen
        if trace.is_none() && line.is_some() {
            return Err(Error::Asked(
                "--line scores a trace's line: give the trace".into(),
            ));
        }
        if trace.is_none() && diff {
            return Err(Error::Asked(
                "--diff shows where a trace differs: give the trace".into(),
            ));
        }
        let Some(trace) = trace else {
            kento::sortable(&settings)?;
            let mapped = kento::mapped(original, &settings)?;
            return Ok(Made::printed(json(&mapped)));
        };
        let line = match line {
            Some(bytes) => {
                let (mask, most) = kento::netpbm::read_pgm("the line", bytes)?;
                let bits = mask
                    .data()
                    .iter()
                    .map(|&v| u8::from(2 * u16::from(v) > u16::from(most)));
                Some(kento::raster::Grey::new(
                    mask.width(),
                    mask.height(),
                    bits.collect(),
                )?)
            }
            None => None,
        };
        let traced = kento::traced(&settings, &trace, line.as_ref())?;
        drop(trace);
        Ok(match diff {
            true => {
                let (scores, difference) =
                    kento::score_and_difference(original, &settings, traced)?;
                Made {
                    out: Some(kento::netpbm::pgm(&difference, 255)?),
                    files: Vec::new(),
                    line: Some(json(&scores)),
                }
            }
            false => Made::printed(json(&kento::score(original, &settings, traced)?)),
        })
    };
    run().map_err(refused)
}

/// `kento survey`: a first palette, at most `colours` of the original's, or `accents`, `more` or `hues` of them.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn survey(
    settings_text: &str,
    original: Vec<u8>,
    width: Option<u32>,
    height: Option<u32>,
    colours: u32,
    accents: Option<u32>,
    more: Option<u32>,
    hues: Option<u32>,
    focus: bool,
) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        let size = size(width, height)?;
        let choice = match (accents, more, hues) {
            (None, None, None) => Choice::All,
            (Some(n), None, None) => Choice::Accents(n),
            (None, Some(n), None) => Choice::More(n),
            (None, None, Some(n)) => Choice::Hues(n),
            _ => return Err(Error::Asked("one of accents, more or hues".into())),
        };
        kento::survey_checked(&settings, size, colours, choice, focus)?;
        let found = kento::survey(original, &settings, size, colours, choice, focus)?;
        Ok(Made::printed(json(&found)))
    };
    run().map_err(refused)
}

/// `kento measure`: what kind of picture the original is.
#[wasm_bindgen]
pub fn measure(
    settings_text: &str,
    original: Vec<u8>,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<Made, JsValue> {
    let run = || {
        let settings = settings(settings_text)?;
        let found = kento::measure(original, &settings, size(width, height)?)?;
        Ok(Made::printed(json(&found)))
    };
    run().map_err(refused)
}

/// A result of numbers as the command line prints it.
fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).expect("a result of numbers serialises")
}
