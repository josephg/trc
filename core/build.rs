//! `DERUST_ID`: a hash of the sources of the compiler and of what compiles it, which decides how its tables lie in
//! memory. Images are good only for the compiler that made them.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// All files below `folder`, in any depth.
fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.push(path);
        }
    }
}
/// What this package consists of, but for hidden files and what cargo makes. A crate of its own that the compiler
/// needs is a folder in here too, so nobody has to name it.
fn parts() -> Vec<PathBuf> {
    let made = |name: &str| name == "target" || name.starts_with('.');
    let entries = fs::read_dir(".")
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap());
    let mut parts: Vec<_> = entries.filter(|name| !made(name)).map(PathBuf::from).collect();
    parts.sort();
    parts
}

fn main() {
    let mut sources = Vec::new();
    for part in parts() {
        println!("cargo:rerun-if-changed={}", part.display());
        if part.is_dir() {
            files(&part, &mut sources);
        } else {
            sources.push(part);
        }
    }
    sources.sort();
    let here = fs::canonicalize(".").unwrap();
    for manifest in sources.iter().filter(|source| source.ends_with("Cargo.toml")) {
        let text = fs::read_to_string(manifest).unwrap();
        for path in text.split("path = \"").skip(1).filter_map(|rest| rest.split('"').next()) {
            let of = manifest.parent().unwrap().join(path);
            let is_inside = fs::canonicalize(&of).is_ok_and(|of| of.starts_with(&here));
            assert!(is_inside, "{}: {path} is outside of core/ and would be left out of DERUST_ID", manifest.display());
        }
    }
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut add = |text: &[u8]| {
        for b in text.iter().chain(&[0]) {
            hash = (hash ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for source in &sources {
        add(source.to_str().unwrap().as_bytes());
        add(&fs::read(source).unwrap());
    }
    add(&Command::new(std::env::var_os("RUSTC").unwrap())
        .arg("-vV")
        .output()
        .unwrap()
        .stdout);
    println!("cargo:rustc-env=DERUST_ID={hash}");
    // Where cargo puts the compiler, `target/release`: see `realstd::places`. Nothing in one that is handed out
    // (`tools/pgo.sh --release`).
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let home = out
        .ancestors()
        .find(|d| d.file_name().is_some_and(|n| n == "build"))
        .and_then(|d| d.parent())
        .filter(|_| std::env::var_os("DERUST_SHIP").is_none());
    println!("cargo:rustc-env=DERUST_BUILT_IN={}", home.and_then(|d| d.to_str()).unwrap_or(""));
    println!("cargo:rerun-if-env-changed=DERUST_SHIP");
}
