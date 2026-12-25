// What rustc says nothing of: fns with `#[test]` in a program that is no test, a module on the way to a type, fields of which the size is open.
#![deny(warnings)]
use begin::start as main;

mod begin {
    pub fn start() {
        super::go(super::Once(Some(1)));
        super::go(super::On(1));
        super::go(super::Og(0..1, None));
        println!("{}", super::unread(true));
        let f = std::string::String::new;
        println!("{:?}", f());
    }
}

struct Once<F>(Option<F>);
struct On<F>(F);
struct Og<S: Iterator>(S, Option<S::Item>);
trait T {}
impl<F> T for Once<F> {}
impl<F> T for On<F> {}
impl<S: Iterator> T for Og<S> {}
fn go(_: impl T) {}

fn unread(c: bool) -> i32 {
    let mut x = 1;
    for i in 0..3 {
        if c {
            continue;
        }
        x = i;
    }
    if c {
        return x;
    }
    println!("not here");
    return 1;
}

#[test]
fn a_test() {
    let _ = std::u8::MAX;
    let mut x = 1;
    x = 2;
    println!("{}", (x));
}
