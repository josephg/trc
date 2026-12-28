//! What goes wrong is told in words, for whoever typed the command.
use std::fmt;

#[derive(Debug)]
pub enum Error {
    Said(String),
    /// Only cargo can go on: the lock file is missing or old, or a package has not been downloaded.
    AskCargo(Wanted),
}
/// What cargo has to do, and why.
#[derive(Debug)]
pub struct Wanted {
    pub why: String,
    /// Also the packages that only other platforms need.
    pub all_platforms: bool,
}
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// With `what` in front of it, such as the package that it is about.
    pub fn of(self, what: impl fmt::Display) -> Error {
        match self {
            Error::Said(text) => Error::Said(format!("{what}: {text}")),
            other => other,
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Said(text) => f.write_str(text),
            Error::AskCargo(wanted) => f.write_str(&wanted.why),
        }
    }
}
macro_rules! fail {
    ($($t:tt)*) => { return Err($crate::error::Error::Said(format!($($t)*))) };
}
pub(crate) use fail;
