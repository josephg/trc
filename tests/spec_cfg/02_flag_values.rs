// Values given by `--cfg`: with blanks, brackets, commas, `=`, not ASCII, empty, like a name, one name with and without a value.
// flags: --cfg 'feature="a-b"' --cfg 'feature="c d"' --cfg 'x="{),"' --cfg 'y="a=b"' --cfg 'z="ä漢"' --cfg 'w=""' --cfg u --cfg 'u="u"' --cfg _under --cfg CamelCase --cfg 'feature="a-b"'
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn main() {
    p(cfg!(feature = "a-b") as i64); p(cfg!(feature = "c d") as i64); p(cfg!(feature = "a") as i64); p(cfg!(x = "{),") as i64); p(cfg!(y = "a=b") as i64); p(cfg!(y = "a") as i64);
    p(cfg!(z = "ä漢") as i64); p(cfg!(w = "") as i64); p(cfg!(w) as i64); p(cfg!(u) as i64); p(cfg!(u = "u") as i64); p(cfg!(_under) as i64); p(cfg!(CamelCase) as i64); p(cfg!(camelcase) as i64);
    #[cfg(all(feature = "a-b", feature = "c d", not(feature = "zz")))] p(7);
    p(cfg!(feature = "a\x2db") as i64); p(cfg!(z = "\u{e4}漢") as i64);
}
