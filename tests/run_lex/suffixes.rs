// Suffixes of literals that are not numbers, where nobody reads the literal.
macro_rules! n { ($($t:tt)*) => { 0 $(+ { let _ = stringify!($t); 1 })* } }
macro_rules! gone { ($($t:tt)*) => {} }
macro_rules! lit { ($l:literal) => { 1 }; ($($t:tt)*) => { 2 } }
extern "C" { fn puts(c: *const u8) -> i32; }
gone!("a"b 'c'd b"x"é b'y'z r#"q"#w);
#[cfg(any())] #[x = "x"suffix] fn f() {}
#[allow("x"suffix)] #[cfg(any())] fn g() {}
fn main() { unsafe { puts(&concat!(stringify!("a"b 'c'd "e" b"x"é f b'y'z r#"q"#w 1u7), "\0").as_bytes()[0]); } }
