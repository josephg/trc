//! Prototypes for docs/design/crates.md. Not part of the compiler.
//!   cratelab io LIST [-j N] [-n REPS]           cost of getting many small files into memory, several ways
//!   cratelab toks OUT ROOT.rs.. [--cfg X]..     dense tokens and symbol text as in an image, for sizes and compression
//!   cratelab load ROOT.rs [-j N] [-n REPS] [--cfg X].. [--all DIR]   module tree of a crate, read and lexed in parallel
#[allow(dead_code)]
#[path = "../../../core/src/util.rs"]
mod util;
#[allow(dead_code)]
#[path = "../../../core/src/par.rs"]
mod par;
mod io;
#[allow(dead_code)]
mod lex;
mod load;
mod toks;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("io") => io::main(&a[2..]),
        Some("toks") => toks::main(&a[2..]),
        Some("load") => load::main(&a[2..]),
        _ => { eprintln!("usage: see main.rs"); std::process::exit(2) }
    }
}
pub fn opt(a: &[String], k: &str, d: usize) -> usize { a.iter().position(|x| x == k).map_or(d, |i| a[i + 1].parse().unwrap()) }
