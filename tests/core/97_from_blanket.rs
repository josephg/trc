// `Box<dyn Error>`-like: a blanket `From` whose other candidates are ruled out by a bound before auto traits look into the type.
use std::error::Error as S; pub struct Error(i32);
impl<E> From<E> for Error where E: S + Send + Sync + 'static { fn from(_: E) -> Error { Error(1) } }
fn f(x: &str) -> Result<i32, Error> { Ok(x.parse()?) }
fn main() { println!("{}", f("x").is_err()); }
