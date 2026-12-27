struct S {
    a: u8,
}
fn main() {
    let _s = S {
        a: 1,
        #[cfg(any())]
        b: (1 2), //~ ERROR expected one of
    };
}
