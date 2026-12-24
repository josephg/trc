macro_rules! file {
    ($i:ident) => {
        mod $i; //~ ERROR
    };
}
fn main() {
    file!(foo);
}
