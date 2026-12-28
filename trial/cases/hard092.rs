use lab::*; fn m() -> usize { let x = None; match x { Some(v) => v.len(), Some("lit") => 2, None => 3 } }
fn main() { show!(m()); }
