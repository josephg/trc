fn first() {}
macro_rules! mp { ($n:expr, $s:ident) => {
        $n($s)
} }
fn main() {
    let v = 0; let b = 0;
    mp!(v, b); //~ ERROR expected function
}
