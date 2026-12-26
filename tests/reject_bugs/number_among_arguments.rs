// A variable whose type is only known as some number is among the arguments: the others borrow all the same.
struct S(Vec<u32>);
fn all(s: &mut S) -> &mut [u32] {
    &mut s.0
}
fn take(_: &mut [u32], _: usize, _: usize) {}
fn scale(_: &mut [u32], _: usize, _: f32) {}
fn own(s: &mut S) {
    let i = 0;
    take(all(s), s.0.len(), i); //~ ERROR
}
fn float(s: &mut S) {
    let x = 0.5;
    scale(all(s), s.0.len(), x); //~ ERROR
}
fn swap(v: &mut Vec<u32>) {
    let i = 0;
    v.swap(v.len() - 1, i); //~ ERROR
}
fn local() {
    let mut v = vec![1, 2, 3];
    let i = 0;
    v.swap(v.len() - 1, i); //~ ERROR
}
fn fine(v: &mut Vec<u32>, s: &mut S) {
    let i = 0;
    let n = v.len();
    v.swap(n - 1, i);
    v.insert(v.len(), i as u32);
    take(all(s), i, i);
}
fn main() {}
