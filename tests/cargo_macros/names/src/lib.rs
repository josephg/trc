use proc_macro::TokenStream;

/// The name of the package that calls it, and what stands in its `word.txt`.
#[proc_macro]
pub fn about(_: TokenStream) -> TokenStream {
    let name = std::env::var("CARGO_PKG_NAME").unwrap();
    let word = std::fs::read_to_string(format!("{}/word.txt", std::env::var("CARGO_MANIFEST_DIR").unwrap())).unwrap();
    format!("{:?}", format!("{name} {}", word.trim())).parse().unwrap()
}
