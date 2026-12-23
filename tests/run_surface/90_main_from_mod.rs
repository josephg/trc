// `main` may be brought by a `use`, also under another name or by a glob.
mod a { pub mod b { pub fn run() -> Result<(), String> { println!("run"); Ok(()) } } }
use a::b::run as main;
