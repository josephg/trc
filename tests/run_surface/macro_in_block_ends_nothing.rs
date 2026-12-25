// A `macro_rules!` in a block is no variable of that: nothing outside of the block ends with it.
fn call(f: impl Fn(i32) -> i32, x: i32) -> i32 { f(x) }

fn lent(y: i32, r: i32) -> i32 {
    let p = &y;
    {
        macro_rules! none { () => {} }
        none!();
    }
    if *p == r {
        macro_rules! one { () => { 1 } }
        return one!();
    }
    *p
}

fn in_argument(y: i32) -> i32 {
    call(|x| x + y, { macro_rules! three { () => { 3 } } three!() })
}

fn main() {
    assert!(lent(5, 5) == 1 && lent(5, 6) == 5);
    assert!(in_argument(4) == 7);
}
