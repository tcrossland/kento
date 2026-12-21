//! Why kento refuses what it is asked, and the particulars some refusals carry for `--errors json`.

use std::fmt;

use serde::Serialize;

/// Why kento couldn't do what it was asked.
///
/// Each refusal's message is the text it has always had; some carry particulars beside it, which `--errors json`
/// writes as fields so a caller need not read them out of the words (`Error::json`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The settings file isn't valid JSON, or doesn't hold valid settings.
    Settings(String),
    /// The original couldn't be decoded.
    Decode(String),
    /// A picture given to be scored in place of a trace couldn't be decoded, isn't opaque, or isn't the frame's size.
    Picture(String),
    /// A trace given to be drawn can't be read, or isn't in the form `schema/trace.schema.json` defines; `layer`
    /// when the refusal is about one layer, whose name is then valid and begins `why`.
    Trace {
        /// The refusal, in kento's words.
        why: String,
        /// The layer it is about, if it is about one.
        layer: Option<String>,
    },
    /// A grid the curve stage was given can't be read, or isn't the grid the settings describe.
    Grid(String),
    /// A run would pass one of its work limits: the curve stage's ([`trace::MOST_VISITS`] and the rest) or a
    /// drawing's steps ([`draw::MOST_DRAW_STEPS`]).
    ///
    /// [`trace::MOST_VISITS`]: crate::trace::MOST_VISITS
    /// [`draw::MOST_DRAW_STEPS`]: crate::draw::MOST_DRAW_STEPS
    Work {
        /// The refusal, in kento's words.
        why: String,
        /// The layer being traced when it would, if the limit is the curve stage's.
        layer: Option<String>,
        /// The limit it would pass.
        limit: Limit,
        /// That limit's value.
        most: u64,
    },
    /// What the caller asked for beyond the settings, such as the size of a picture, is out of bounds.
    Asked(String),
    /// A search for a coarseness was asked for what it can't give: no trace within its budget, when `over` gives
    /// the coarsest trace's bytes and the budget, or a range it can't search.
    Budget {
        /// The refusal, in kento's words.
        why: String,
        /// The coarsest trace's bytes and the budget, when no trace is within it.
        over: Option<Over>,
    },
}

/// A work limit a run would pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Limit {
    /// Points visited fitting ([`trace::MOST_VISITS`](crate::trace::MOST_VISITS)).
    Visits,
    /// Points held at once ([`trace::MOST_POINTS`](crate::trace::MOST_POINTS)).
    Points,
    /// Points in one loop ([`trace::MOST_POINTS`](crate::trace::MOST_POINTS)).
    LoopPoints,
    /// Bytes of path data ([`trace::MOST_TRACE_BYTES`](crate::trace::MOST_TRACE_BYTES)).
    TraceBytes,
    /// Bytes of stage text ([`trace::MOST_STAGE_BYTES`](crate::trace::MOST_STAGE_BYTES)).
    StageBytes,
    /// A drawing's steps ([`draw::MOST_DRAW_STEPS`](crate::draw::MOST_DRAW_STEPS)).
    DrawSteps,
}

impl Limit {
    /// Its name in a refusal's JSON.
    fn name(self) -> &'static str {
        match self {
            Limit::Visits => "visits",
            Limit::Points => "points",
            Limit::LoopPoints => "loop-points",
            Limit::TraceBytes => "trace-bytes",
            Limit::StageBytes => "stage-bytes",
            Limit::DrawSteps => "draw-steps",
        }
    }
}

/// How far over its budget a search's coarsest trace is, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Over {
    /// The coarsest trace's length.
    pub coarsest: u64,
    /// The budget it is over.
    pub budget: u64,
}

impl Error {
    /// A refusal about the trace as a whole.
    pub(crate) fn trace(why: impl Into<String>) -> Error {
        Error::Trace {
            why: why.into(),
            layer: None,
        }
    }

    /// A refusal about the trace's layer `layer`, a valid name, which the message begins with.
    pub(crate) fn layer(layer: &str, why: impl fmt::Display) -> Error {
        Error::Trace {
            why: format!("layer {layer}: {why}"),
            layer: Some(layer.to_string()),
        }
    }

    /// Its kind, as `--errors json` names it.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Settings(_) => "settings",
            Error::Decode(_) => "original",
            Error::Picture(_) => "picture",
            Error::Trace { .. } => "trace",
            Error::Grid(_) => "grid",
            Error::Work { .. } => "work",
            Error::Asked(_) => "asked",
            Error::Budget { .. } => "budget",
        }
    }

    /// The refusal as one line of JSON, without a newline: its kind, its message as `Display` gives it, and its
    /// particulars where it has them.
    pub fn json(&self) -> String {
        self.refusal().line()
    }

    /// The refusal as `--errors json` writes it (`json`).
    pub fn refusal(&self) -> Refusal<'_> {
        let mut said = Refusal::new(self.kind(), self.to_string());
        match self {
            Error::Trace { layer, .. } => said.layer = layer.as_deref(),
            Error::Work {
                layer, limit, most, ..
            } => {
                said.layer = layer.as_deref();
                said.limit = Some(limit.name());
                said.most = Some(*most);
            }
            Error::Budget { over: Some(o), .. } => {
                said.coarsest = Some(o.coarsest);
                said.budget = Some(o.budget);
            }
            _ => {}
        }
        said
    }
}

/// A refusal as `--errors json` writes it, its keys in this order.
#[derive(Serialize)]
pub struct Refusal<'a> {
    refused: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    trace: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    layer: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    most: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    coarsest: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    budget: Option<u64>,
}

impl Refusal<'_> {
    /// A refusal of kind `refused` with `message` and no particulars, as the command line makes for arguments it
    /// can't parse (`usage`) and files it can't read or write (`file`).
    pub fn new<'a>(refused: &'static str, message: String) -> Refusal<'a> {
        Refusal {
            refused,
            message,
            trace: None,
            layer: None,
            limit: None,
            most: None,
            coarsest: None,
            budget: None,
        }
    }

    /// As one line of JSON, without a newline.
    ///
    /// # Panics
    ///
    /// Never: a refusal is strings and numbers, which are always written as JSON.
    pub fn line(&self) -> String {
        serde_json::to_string(self).expect("a refusal is strings and numbers")
    }
}

impl<'a> Refusal<'a> {
    /// The refusal about the trace at `trace`, one of several a command was given: its message begins with the
    /// path, which is also given as `trace`.
    pub fn about(mut self, trace: &'a str) -> Refusal<'a> {
        self.message = format!("{trace}: {}", self.message);
        self.trace = Some(trace);
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Settings(why) => write!(f, "settings: {why}"),
            Error::Decode(why) => write!(f, "original: {why}"),
            Error::Picture(why) => write!(f, "picture: {why}"),
            Error::Trace { why, .. } => write!(f, "trace: {why}"),
            Error::Grid(why) => write!(f, "{why}"),
            Error::Work { why, .. } => write!(f, "work: {why}"),
            Error::Asked(why) => write!(f, "{why}"),
            Error::Budget { why, .. } => write!(f, "budget: {why}"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_a_line_of_json_its_particulars_beside_its_message() {
        let work = Error::Work {
            why: "tracing night would visit more than 9 points, the most a run may".into(),
            layer: Some("night".into()),
            limit: Limit::Visits,
            most: 9,
        };
        let over = Error::Budget {
            why: "the coarsest trace, 8 times as coarse, is 120 bytes, over the budget of 100"
                .into(),
            over: Some(Over {
                coarsest: 120,
                budget: 100,
            }),
        };
        for (error, line) in [
            (
                Error::Settings("frame: 0 × 4".into()),
                r#"{"refused":"settings","message":"settings: frame: 0 × 4"}"#,
            ),
            (
                Error::Decode("it is truncated".into()),
                r#"{"refused":"original","message":"original: it is truncated"}"#,
            ),
            (
                Error::trace("it has no layers"),
                r#"{"refused":"trace","message":"trace: it has no layers"}"#,
            ),
            (
                Error::layer("sea", "'H' is no command here"),
                r#"{"refused":"trace","message":"trace: layer sea: 'H' is no command here","layer":"sea"}"#,
            ),
            (
                Error::Grid("blocks.pgm is missing".into()),
                r#"{"refused":"grid","message":"blocks.pgm is missing"}"#,
            ),
            (
                work,
                r#"{"refused":"work","message":"work: tracing night would visit more than 9 points, the most a run may","layer":"night","limit":"visits","most":9}"#,
            ),
            (
                Error::Asked("the size is 0 × 4: it has no area".into()),
                r#"{"refused":"asked","message":"the size is 0 × 4: it has no area"}"#,
            ),
            (
                over,
                r#"{"refused":"budget","message":"budget: the coarsest trace, 8 times as coarse, is 120 bytes, over the budget of 100","coarsest":120,"budget":100}"#,
            ),
            (
                Error::Budget {
                    why: "the finest coarseness tried is 9".into(),
                    over: None,
                },
                r#"{"refused":"budget","message":"budget: the finest coarseness tried is 9"}"#,
            ),
        ] {
            assert_eq!(error.json(), line);
        }
        assert_eq!(
            Refusal::new("usage", "unknown option --x".into()).line(),
            r#"{"refused":"usage","message":"unknown option --x"}"#
        );
        assert_eq!(
            Error::layer("sea", "'H' is no command here")
                .refusal()
                .about("b.json")
                .line(),
            r#"{"refused":"trace","message":"b.json: trace: layer sea: 'H' is no command here","trace":"b.json","layer":"sea"}"#
        );
    }
}
