// What a `cfg` takes away needs no feature, on whichever side of it the attribute is.
#[cfg(any())]
#[doc(cfg(unix))]
fn a() {}
#[doc(masked)]
#[cfg(any())]
fn b() {}
#[cfg(any())]
#[used(linker)]
static C: u8 = 0;
#[used(linker)]
#[cfg(any())]
static D: u8 = 0;
fn main() { println!("1"); }
