use std::fmt;

/// Why kento couldn't do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The settings file isn't valid JSON, or doesn't hold valid settings.
    Settings(String),
    /// The original couldn't be decoded.
    Decode(String),
    /// A trace given to be drawn can't be read, or isn't in the form `schema/trace.schema.json` defines.
    Trace(String),
    /// A grid the curve stage was given can't be read, or isn't the grid the settings describe.
    Grid(String),
    /// Tracing the grids would pass one of a run's work limits (`fit::Allowance::run`).
    Work(String),
    /// What the caller asked for beyond the settings, such as the size of a picture, is out of bounds.
    Asked(String),
    /// A search for a coarseness was asked for what it can't give: no trace within its budget, or a range it can't
    /// search.
    Budget(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Settings(why) => write!(f, "settings: {why}"),
            Error::Decode(why) => write!(f, "original: {why}"),
            Error::Trace(why) => write!(f, "trace: {why}"),
            Error::Grid(why) => write!(f, "{why}"),
            Error::Work(why) => write!(f, "work: {why}"),
            Error::Asked(why) => write!(f, "{why}"),
            Error::Budget(why) => write!(f, "budget: {why}"),
        }
    }
}

impl std::error::Error for Error {}
