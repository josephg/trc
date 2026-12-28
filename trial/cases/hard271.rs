use lab::*; trait T { fn n(&self) -> u8; } impl T for u8 { fn n(&self) -> u8 { *self } } struct H<'a> { t: &'a dyn T, s: &'a [u8] }
fn mk(b: bool) -> Box<dyn T> { if b { return Box::new(1u8) } Box::new(2u8) }
fn main() { let a = [1u8, 2]; let h = H { t: &7u8, s: &a }; show!(h.t.n(), h.s.len()); let all: [&dyn T; 2] = [&1u8, h.t]; show!(all[0].n() + all[1].n()); show!(mk(true).n(), mk(false).n()); let o: Option<&dyn T> = Some(&3u8); show!(o.unwrap().n()); }
