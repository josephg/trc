use lab::*; fn m() -> usize { let mut x = None; if false { x = Some(Default::default()) } match x { Some(v) if { let n: usize = str::len(v); n > 9 } => 1, Some("lit") => 2, _ => 3 } }
fn main() { show!(m()); }
