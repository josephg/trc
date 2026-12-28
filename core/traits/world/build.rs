//! `TRAITS_HASH`: a hash of the sources of the solver and of this crate, so that a comparison can say what it tested.
//! `core/traits/check.py` works out the same from the files.
use std::{fs, path::Path};

fn add(folder: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            add(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path.to_str().unwrap().to_string());
        }
    }
}

fn main() {
    let mut files = vec![];
    for folder in ["../src", "src"] {
        println!("cargo:rerun-if-changed={folder}");
        add(Path::new(folder), &mut files);
    }
    files.sort();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for file in &files {
        for byte in file.bytes().chain([0]).chain(fs::read(file).unwrap()).chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=TRAITS_HASH={hash:016x}");
}
