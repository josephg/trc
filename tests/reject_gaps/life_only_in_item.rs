fn sum<I>(i: I) -> i32 where I: for<'a> Iterator<Item = &'a i32> { //~ ERROR binding for associated type `Item` references lifetime `'a`
    i.sum()
}
fn main() { sum([1].iter()); }
