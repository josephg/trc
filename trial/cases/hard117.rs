use lab::*; #[derive(Clone, Copy, PartialEq)] enum C { R, G }
fn main() { let c = C::G; show!(c == C::G, c == C::R, c != C::R); match c { C::R => show!("r"), C::G => show!("g") } }
