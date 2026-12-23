//! `DERUST_ID`: a hash of the sources of the compiler. Images are good only for the compiler that made them.
fn main() {
    let mut l: Vec<_> = ["src", "src/lib", "src/wasi"].iter().flat_map(|d| std::fs::read_dir(d).unwrap()).map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect();
    l.sort();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for p in l { for b in std::fs::read(&p).unwrap().into_iter().chain([0]) { h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3); } }
    println!("cargo:rustc-env=DERUST_ID={h}");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-env-changed=DERUST_IMAGES");
}
