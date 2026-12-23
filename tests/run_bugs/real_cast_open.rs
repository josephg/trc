trait Tr<T> { fn tr(self) -> T; fn sat(self) -> T; fn ch(self) -> Option<T>; }
macro_rules! m { ($($f:ty),+ => $t:ty;) => { $(impl Tr<$t> for $f { fn tr(self) -> $t { self as _ }
 fn sat(self) -> $t { if self > <$t>::MAX as _ { <$t>::MAX } else if self < <$t>::MIN as _ { <$t>::MIN } else { self as _ } }
 fn ch(self) -> Option<$t> { if self > <$t>::MAX as _ || self < <$t>::MIN as _ { None } else { Some(self as _) } } })+ } }
m! { u16, u32, u64 => u16; }
fn main() { println!("{} {:?} {}", Tr::<u16>::tr(70000u32), Tr::<u16>::ch(70000u64), Tr::<u16>::sat(70000u32)); }
