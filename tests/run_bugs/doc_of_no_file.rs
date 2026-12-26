// flags: --edition 2021
// `cfg` behind it cuts out an attribute that names a missing file (reqwest-middleware). A macro in the value of
// `link_name` may be named by its path (gemm).
#[doc = include_str!("../../no/such/file.md")]
#[cfg(no_such_cfg)]
pub struct Readme;
#[unsafe(export_name = ::core::concat!("doc_of_", "no_file_f"))]
extern "C" fn f() -> u8 { 7 }
unsafe extern "C" {
    #[link_name = std::concat!("doc_of_", "no_file_f")]
    safe fn g() -> u8;
}
fn main() { println!("{} {}", f(), g()); }
