// A failing `assert_eq!` panics before its temporaries are dropped; one of `assert!` are gone by then.
extern "C" { fn putchar(c: i32) -> i32; } struct D(u8); impl Drop for D { fn drop(&mut self) { unsafe { putchar(self.0 as i32); } } } impl D { fn n(&self) -> u8 { self.0 } }
fn main() { assert_eq!(D(b'a').n(), b'a'); assert!(D(b'b').n() == b'b'); assert_ne!(D(b'c').n(), D(b'd').n()); assert_eq!(D(b'e').n(), D(b'f').n()); }
