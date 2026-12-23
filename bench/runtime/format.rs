//! Formatting without output: what is written is only summed up.
use std::fmt::{self, Write};
static mut SIZE: u32 = 200000;
/// The size of the work, read so that no compiler knows it.
fn size() -> u32 { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
struct Sum { hash: u64, len: usize }
impl Write for Sum {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.len += s.len();
        for b in s.as_bytes() { self.hash = self.hash.wrapping_mul(31).wrapping_add(*b as u64); }
        Ok(())
    }
}
#[derive(Debug)]
struct Point { x: i32, y: Option<u8>, name: &'static str }
struct Hex(u32);
impl fmt::Display for Hex { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "<{:08x}>", self.0) } }
fn work(o: &mut Sum) -> fmt::Result {
    for n in 0..size() as i32 {
        let p = Point { x: n - 500, y: if n & 1 == 0 { Some(n as u8) } else { None }, name: "some \"name\"" };
        write!(o, "{} {}", n, p.name)?;
        write!(o, "{:?} {:>8.3} {:#x}", p, n as f64 / 7.0, n)?;
        write!(o, "{} {:e} {:+05}", Hex(n as u32), n as f64 * 1e10, p.x)?;
        write!(o, "{:?} {}", [n, n / 3], n as f32 / 3.0)?;
    }
    Ok(())
}
fn main() {
    let mut o = Sum { hash: 0, len: 0 };
    work(&mut o).unwrap();
    println!("{} {}", o.hash, o.len);
}
