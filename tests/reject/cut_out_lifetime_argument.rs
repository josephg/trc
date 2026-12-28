// A lifetime alone is no value of an associated type.
#[cfg(any())]
fn f() {
    g::<Item = 'a>(); //~ ERROR
}
fn main() {}
