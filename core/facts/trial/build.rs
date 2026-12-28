//! `SOURCES`: a hash of the sources of the engine, of `holding` and of this trial, printed with every result, so that
//! nobody can test another version than he thinks. `tools/facts.py` works it out too.
use std::{fs, path::Path};

fn files(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found)
        } else {
            found.push(path)
        }
    }
}
fn main() {
    let mut found = vec![];
    for folder in ["../../holding/src", "../src", "src"] {
        println!("cargo:rerun-if-changed={folder}");
        files(Path::new(folder), &mut found);
    }
    found.sort();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for file in found {
        for byte in fs::read(file).unwrap() {
            hash = (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=SOURCES={hash:016x}");
}
