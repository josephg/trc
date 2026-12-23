// How long the temporaries of `format_args!` live, and stdio.
use std::fmt;
struct D(&'static str); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
impl fmt::Display for D { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str(self.0) } }
fn d(s: &'static str) -> D { println!("make {s}"); D(s) }
fn n(i: i32) -> i32 { i + 1 }
struct H<'a> { a: fmt::Arguments<'a>, b: i32 }
fn show(a: fmt::Arguments) -> i32 { println!("show {a}"); 1 }
fn main() {
    let x = format_args!("x={} {}", n(1), 5);
    println!("{x}"); println!("{x}");
    { let y = format_args!("y={}", d("a")); println!("{y}"); println!("end"); }
    { let y = (format_args!("y={}", d("b")), 1); println!("{}", y.0); println!("end"); }
    { let y = H { a: format_args!("y={}", d("c")), b: 2 }; println!("{} {}", y.a, y.b); println!("end"); }
    { let y = &format_args!("y={}", d("d")); println!("{y}"); println!("end"); }
    { let y = { format_args!("y={}", d("e")) }; println!("{y}"); println!("end"); }
    { let y = if n(1) == 2 { format_args!("y={}", d("f")) } else { format_args!("n") }; println!("{y}"); println!("end"); }
    { let y = match 1 { 1 => format_args!("y={}", d("g")), _ => format_args!("") }; println!("{y}"); println!("end"); }
    { let y = show(format_args!("y={}", d("h"))); println!("{y}"); println!("end"); }
    { let z = d("i"); let y = format_args!("y={}", z); println!("{y}"); println!("end"); }
    { let y; y = show(format_args!("y={}", d("j"))); println!("{y}"); }
    match format_args!("m={}", d("k")) { a => println!("{a}") }
    println!("done");
}
