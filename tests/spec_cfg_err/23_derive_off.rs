// E0277: a derive that is off
#[cfg_attr(off, derive(Clone, Copy))] struct S;
fn f<T: Copy>(_t: T) {}
fn main() {
    f(S); //~
}
