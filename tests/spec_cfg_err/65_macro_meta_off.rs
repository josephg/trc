// E0425: a cfg that arrives as `meta`
macro_rules! d { ($(#[$a:meta])* $n:ident) => { $(#[$a])* fn $n() {} } }
d!(#[cfg(all())] g);
d!(#[cfg(off)] f);
fn main() {
    g();
    f(); //~
}
