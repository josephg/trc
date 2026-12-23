// A method with `self: *const T` takes a `*mut T`.
trait T { fn f(self) -> u32; fn g(&self) -> u8 { 1 } } impl T for *const u16 { fn f(self) -> u32 { unsafe { *self as u32 + 1 } } }
fn main() { let mut d = 3u16; let p = &raw mut d; println!("{}", p.f()); println!("{}", (p as *const u16).g()); }
