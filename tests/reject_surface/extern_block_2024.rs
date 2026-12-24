// flags: --edition 2024
unsafe extern "C" { fn a(); }
extern "C" { fn b(); } //~ ERROR extern blocks must be unsafe
fn main() {}
