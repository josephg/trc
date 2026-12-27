// The old value of a `Box` is dropped where it gets a new one: what is in it must not be lent then. It was let through, and `r` wrote into memory that
// was free, or belonged to `y`.
fn main() {
    let mut x: Box<[u64; 4]> = Box::new([1; 4]);
    let r = &mut *x;
    x = Box::new([2; 4]); //~ ERROR
    let y = Box::new([3u64; 4]);
    r[2] = 99;
    println!("{x:?} {y:?}");
}
