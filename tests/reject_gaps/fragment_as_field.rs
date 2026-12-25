macro_rules! field {
    ($s:expr, $i:literal) => {
        $s.$i //~ ERROR
    };
}
fn main() {
    let t = (1, 2);
    let _ = field!(t, 0);
}
