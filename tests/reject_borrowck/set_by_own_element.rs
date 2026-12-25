// E0502
// The index is read after `index_mut` has the `Vec`; the right side was read before it.
fn main() {
    let mut a = vec![0, 1];
    let i = 1;
    a[i] = a[0] + a.len();
    a[a[i]] = a.len(); //~ ERROR
    println!("{a:?}");
}
