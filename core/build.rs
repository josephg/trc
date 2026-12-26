//! `DERUST_ID`: a hash of the sources of the compiler and of what compiles it, which decides how its tables lie in
//! memory. Images are good only for the compiler that made them.
fn main() {
    let mut l: Vec<_> = ["src", "src/lib", "src/wasi"]
        .iter()
        .flat_map(|d| std::fs::read_dir(d).unwrap())
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    l.sort();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let rustc = std::process::Command::new(std::env::var_os("RUSTC").unwrap())
        .arg("-vV")
        .output()
        .unwrap()
        .stdout;
    let texts = l.iter().map(|p| std::fs::read(p).unwrap()).chain([rustc]);
    for t in texts {
        for b in t.into_iter().chain([0]) {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=DERUST_ID={h}");
    // Where cargo puts the compiler, `target/release`: see `realstd::places`. Nothing in one that is handed out
    // (`tools/pgo.sh --release`).
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let home = out
        .ancestors()
        .find(|d| d.file_name().is_some_and(|n| n == "build"))
        .and_then(|d| d.parent())
        .filter(|_| std::env::var_os("DERUST_SHIP").is_none());
    println!("cargo:rustc-env=DERUST_BUILT_IN={}", home.and_then(|d| d.to_str()).unwrap_or(""));
    println!("cargo:rerun-if-env-changed=DERUST_SHIP");
    println!("cargo:rerun-if-changed=src");
}
