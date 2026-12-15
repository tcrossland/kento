use std::fmt;

/// Why kento couldn't do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The settings file isn't valid JSON, or doesn't hold valid settings.
    Settings(String),
    /// The original couldn't be decoded.
    Decode(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Settings(why) => write!(f, "settings: {why}"),
            Error::Decode(why) => write!(f, "original: {why}"),
        }
    }
}

impl std::error::Error for Error {}
