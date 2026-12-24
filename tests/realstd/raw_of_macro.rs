// `&raw const` of what a macro makes: `*p` and a `static mut` are not read, so nothing is unsafe. Found by cratefuzz.
static mut T: [u8; 2] = [1, 2];
macro_rules! same { ($e:expr) => { $e } }
macro_rules! again { ($e:expr) => { same!(($e)) } }
macro_rules! deref { ($e:expr) => { *$e } }
macro_rules! t { () => { T } }
fn main() {
    let x = 5;
    let p = &raw const x;
    let l = [&raw const same!(*p), &raw const (same!(*p)), &raw const again!(*p), &raw const deref!(p), &raw const (same! { (*p) })];
    println!("{}", l.iter().all(|q| *q == p));
    let l = [&raw const same!(T), &raw const (again!(T)), &raw const t!()];
    println!("{}", l.iter().all(|q| unsafe { (**q)[1] } == 2));
    println!("{}", unsafe { *&raw const same!(T)[1] });
}
