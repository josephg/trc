// `extern "C"` methods through a vtable: with `self` in a box, which is one word for the method and two for the caller, and by reference.
trait X { extern "C" fn a(&self) -> i32; extern "C" fn b(self: Box<Self>) -> i32; extern "C" fn c(self: Box<Self>, x: i64, y: (i32, i64, i64)) -> [i64; 4]; }
struct F(i32); impl X for F { extern "C" fn a(&self) -> i32 { self.0 } extern "C" fn b(self: Box<Self>) -> i32 { self.0 + 1 } extern "C" fn c(self: Box<Self>, x: i64, y: (i32, i64, i64)) -> [i64; 4] { [self.0 as i64, x, y.0 as i64, y.2] } }
fn main() { more(); let x: Box<dyn X> = Box::new(F(4)); assert!(x.a() == 4); assert!(x.b() == 5); let x: Box<dyn X> = Box::new(F(4)); assert!(x.c(2, (3, 4, 5)) == [4, 2, 3, 5]); }
trait Y { extern "C" fn a(&self, x: i64, y: (i32, i64, i64), z: f64) -> [i64; 4]; }
 impl Y for F { extern "C" fn a(&self, x: i64, y: (i32, i64, i64), z: f64) -> [i64; 4] { [self.0 as i64, x, y.0 as i64 + z as i64, y.2] } }
fn more() { let x: Box<dyn Y> = Box::new(F(4)); assert!(x.a(2, (3, 4, 5), 1.0) == [4, 2, 4, 5]); }
