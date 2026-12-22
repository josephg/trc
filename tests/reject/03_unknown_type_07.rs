enum N<T> {
    No,
    Yes(T),
}
fn get<T>() -> T {
    loop {}
}
fn main() {
    let x = get(); let y = x as u8;
}
