// What is off as a macro call may hold any tokens; strings, chars and comments with brackets and attributes in them.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[cfg(off)] anything! { fn ( ) [ ; ; ] => ~ $x @ # ! 'a 'b' "}" 0x1F 1.5 r#"}"# b"\xff" .. ... <- }
#[cfg(off)] anything!(#[cfg(on)] {}{} , ,);
#[cfg(off)] fn f() { anything![ 1 2 3 ]; let s = "} \" }"; let c = '}'; let l: &'static u8; /* } /* } */ */ } // }
#[cfg(not(off))] fn f() -> i64 { 1 }
/* #[cfg(off)] */ fn g() -> i64 { 2 } // #[cfg(off)]
#[cfg(off)] const X: &str = "; fn h() {"; #[cfg(off)] const Y: char = ';'; fn h() -> i64 { 3 }
#[cfg(off)] static Z: [(u8, u8); 2] = [(1, 2); { fn i() -> i64 { 0 } 2 }]; fn i() -> i64 { 4 }
fn main() { p(f()); p(g()); p(h()); p(i()); }
