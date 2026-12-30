// A method of `T::Item` comes from a trait that is in scope, as the one that is implemented here, and not from any bound of it.
use std::fmt;
trait Offset: Clone + fmt::Debug { fn n(&self) -> i32; }
trait Zone { type Offset: Offset; fn off(&self) -> Self::Offset; }
#[derive(Clone, Debug)] struct Utc; impl Offset for Utc { fn n(&self) -> i32 { 0 } } impl fmt::Display for Utc { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("Z") } }
struct Here; impl Zone for Here { type Offset = Utc; fn off(&self) -> Utc { Utc } }
struct Date<T: Zone>(i32, T::Offset);
impl<T: Zone> fmt::Debug for Date<T> { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { self.0.fmt(f)?; self.1.fmt(f) } }
impl<T: Zone> fmt::Display for Date<T> where T::Offset: fmt::Display { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { self.0.fmt(f)?; self.1.fmt(f) } }
extern "C" { fn write(fd: i32, p: *const std::ffi::c_void, n: usize) -> isize; }
fn main() { println!("{}", Here::two(4)); let d: Date<Here> = Date(5, Here.off()); println!("{d} {d:?} {}", d.1.n()); println!("{}", unsafe { write(1, &[] as *const _, 0) }); }
mod casts { pub trait NumCast: Sized { fn from<T>(t: T) -> Option<Self>; } impl NumCast for u64 { fn from<T>(_: T) -> Option<u64> { None } } }
trait Radix { type Base: Copy; type Double: casts::NumCast + From<Self::Base> + From<u8> + std::ops::Add<Output = Self::Double>; fn two(b: Self::Base) -> Self::Double { Self::Double::from(b) + Self::Double::from(1u8) } }
impl Radix for Here { type Base = u32; type Double = u64; }
