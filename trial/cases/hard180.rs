use lab::*; trait Area { fn area(&self) -> u32; fn double(&self) -> u32 { self.area() * 2 } }
struct Sq(u32); impl Area for Sq { fn area(&self) -> u32 { self.0 * self.0 } }
impl<T: Area> Area for Vec<T> { fn area(&self) -> u32 { let mut n = 0; for x in self { n += x.area(); } n } }
fn total<T: Area + ?Sized>(t: &T) -> u32 { t.double() }
fn main() { let mut v = Vec::new(); v.push(Sq(1)); v.push(Sq(2)); show!(total(&v), total(&v[1])); }
