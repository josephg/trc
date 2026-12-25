// `r as &_` is a `&dyn Error` if the closure is to give one.
use std::{error::Error, fmt};
#[derive(Debug)] struct C<E>(Option<E>);
impl<E: fmt::Debug> fmt::Display for C<E> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("c") } }
impl<E: Error + 'static> Error for C<E> { fn source(&self) -> Option<&(dyn Error + 'static)> { self.0.as_ref().map(|r| r as &_) } }
fn main() { let e = C(Some("x".parse::<u8>().unwrap_err())); println!("{}", e.source().unwrap()); }
