// Documentation comments in macros: nothing in a matcher, attributes in what is matched, raw strings as text.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(s: &str) { let b = s.as_bytes(); let mut i = 0; while i < b.len() { unsafe { putchar(b[i] as i32); } i += 1; } unsafe { putchar(10); } }
macro_rules! none { (/** ab */ $x:expr, /// cd
) => { $x }; }
macro_rules! text { ($(#[$y:meta])*) => { $( p(stringify!($y)); )* } }
macro_rules! item { ($(#[$m:meta])* struct $n:ident;) => { $(#[$m])* struct $n; } }
macro_rules! m { ($(#[$y:meta])*) => { $( p(stringify!($y)); p(stringify!(#[$y])); )* } }
item! { /// Here "#
    struct S; }
fn main() {
    if none!(3,) == 3 { p("ok"); }
    text! { /// one
        /// "two"
        /** "## three
"### */
        #[doc = "four"]
        #[inline]
    }
    p(stringify!(doc = "x")); p(stringify!(doc="x")); m!(#[cfg(a, b= "c")] #[a::b] #[p = "z"]);
    let _ = S;
}
