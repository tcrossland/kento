use std::fmt;

/// Why kento couldn't do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The settings file isn't valid JSON, or doesn't hold valid settings.
    Settings(String),
    /// The original couldn't be decoded.
    Decode(String),
    /// The settings ask for an operation kento doesn't do yet.
    NotYet(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Settings(why) => write!(f, "settings: {why}"),
            Error::Decode(why) => write!(f, "original: {why}"),
            Error::NotYet(what) => write!(f, "settings: {what} is not supported yet"),
        }
    }
}

impl std::error::Error for Error {}
