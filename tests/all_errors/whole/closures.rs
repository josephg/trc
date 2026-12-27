// Closures with another number of parameters, or another value, than what takes them asks for.
fn give(work: impl Fn() -> u8) {
    work();
}

fn change<F: Fn(u8) -> u8>(work: F) {
    work(1);
}

fn boxed() -> Box<dyn Fn() -> u8> {
    Box::new(|| 1u16)
}

fn main() {
    let _a: &dyn Fn() -> u8 = &|| "a";
    let _b: fn() -> u8 = || "b";
    give(|| "c");
    change(|x| "d");
    change(|| 1);
    let _e = vec![1u8].into_iter().filter(|x| 1).count();
    let _f = vec![1u8].into_iter().map(|x, y| 1).count();
    let _g = |x: u8| -> u8 { "g" };
    boxed();
}
