// E0521
// What an `impl Trait` holds is asked for by the fn that it is given to.
fn mk<'a>(v: &'a str) -> impl FnOnce() + Send + 'a { move || println!("{}", v) }
fn f(v: &str) {
    std::thread::spawn(mk(v)); //~ ERROR
}
fn main() { f("a") }
