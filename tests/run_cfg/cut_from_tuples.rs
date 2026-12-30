// A tuple from which a `cfg` cuts all elements but one stays a tuple.
union Bits {
    a: u8,
    b: i8,
}
fn main() {
    let t = (#[cfg(any())] 1, #[cfg(all())] 2);
    println!("{:?}", t);
    let whole: &'static Bits = &Bits { a: 255 };
    println!("{}", unsafe { whole.b });
    let boxed = vec![1, 2].into_boxed_slice();
    println!("{}", (&boxed as &[_]).into_iter().count());
}
