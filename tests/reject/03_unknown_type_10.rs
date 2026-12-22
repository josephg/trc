enum N<T> {
    No,
    Yes(T),
}
fn get<T>() -> T {
    loop {}
}
fn main() {
    let x = get() == get();
}
