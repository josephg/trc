// A block or `if` that is a statement gives `()`, which tells what is asked for in it.
trait Made {
    fn made() -> Self;
}
impl Made for () {
    fn made() {
        println!("made");
    }
}
impl Made for u8 {
    fn made() -> u8 {
        7
    }
}
fn make<T: Made>() -> T {
    T::made()
}
macro_rules! twice {
    ($body:block) => {
        $body
        $body
        println!("twice");
    };
}
fn main() {
    if std::env::args().count() > 0 {
        make()
    } else {
        return;
    }
    match 1 {
        1 => make(),
        _ => return,
    }
    {
        make()
    }
    unsafe { make() }
    twice!({ make() });
    let last: u8 = make();
    println!("{last}");
}
