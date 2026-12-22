extern "C" { fn exit(x: u32); } trait D { const A: u32 = Self::B; const B: u32 = Self::A; } struct G; impl D for G {} fn main() { unsafe { exit(G::A + 3) } }
