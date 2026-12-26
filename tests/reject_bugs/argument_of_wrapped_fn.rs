// Only a constructor extends what it borrows, in parentheses as without.
fn id<T>(x: T) -> T {
    x
}
fn number() -> i32 {
    3
}
fn main() {
    let x = (id)(&number()); //~ ERROR
    let f = id;
    let y = (f)(&(number(), 1)); //~ ERROR
    println!("{x} {}", y.0);
}
