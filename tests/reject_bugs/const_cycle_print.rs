trait D { const BAR: u32 = R; } const R: u32 = <G>::BAR; struct G; impl D for G {} fn main() {}
