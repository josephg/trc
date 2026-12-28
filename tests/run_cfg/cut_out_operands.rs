// A `cfg` before a statement that is a single operand, with all that is before and behind that, cuts all of it out.
fn items(l: impl Iterator<Item: >) -> usize {
    l.count()
}
macro_rules! cut {
    ($e:expr) => {
        #[cfg(any())]
        $e;
    };
}
fn main() {
    #[cfg(any())]
    &raw const a.b;
    #[cfg(any())]
    -a.0.1.c::<Vec<u8>>(1 + 2)[3 < 4]?;
    #[cfg(any())]
    return a..b;
    #[cfg(any())]
    |a: u8| a = b;
    #[cfg(any())]
    m!(a = b);
    #[cfg(any())]
    if a { b } else { c }.d;
    #[cfg(any())]
    a::<impl_<Item: >>();
    cut!(a = 2);
    println!("{}", items([1, 2].iter()));
    #[cfg(any())]
    break 'a a + b
}
