// E0425: an expansion that is cut out leaves nothing
macro_rules! d { ($n:ident) => { #[cfg(off)] fn $n() {} } }
d!(f);
fn main() {
    f(); //~
}
