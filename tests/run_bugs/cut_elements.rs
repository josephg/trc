// All of these are cut out, and are right as what they would be.
struct S<T> {
    a: T,
}
fn takes(a: u8, #[cfg(any())] b: Vec<Box<dyn Fn(u8) -> u8>>) -> u8 {
    a
}
fn main() {
    let s = S {
        a: 1,
        #[cfg(any())]
        b,
        #[cfg(any())]
        c: if x { 1 } else { S { a: 2 }.a },
    };
    let S {
        a,
        #[cfg(any())]
            b: Some(1..=3) | None,
        #[cfg(any())]
        ref mut c,
    } = s;
    let l = [1, #[cfg(any())] (2 + { 3 }), #[cfg(any())] vec![1, 2]];
    let f = |#[cfg(any())] x: Vec<u8>, y: u8| y + takes(a, #[cfg(any())] &mut [1, 2]);
    match f(3) {
        #[cfg(any())]
        1 if let Some(x) = y => return,
        #[cfg(any())]
        A::B { x, .. } | C(1, ..) => {}
        #[cfg(any())]
        x @ 1.. => match x { _ => 1 }.y(),
        n => println!("{n} {}", l.len()),
    }
}
