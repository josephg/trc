extern "C" { fn exit(x: u32); } trait D { const BAR: u32 = R; } const R: u32 = <G>::BAR; struct G; impl D for G {} fn main() { unsafe { exit(R + 3) } }
