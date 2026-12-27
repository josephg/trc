// What may need to be dropped in a constant or `const fn`: also what is left of a value that has moved in parts, even
// if that is nothing.
#![allow(dead_code)]

struct D(u8);
impl Drop for D {
    fn drop(&mut self) {}
}
struct W<T>(T);

const fn of_tuple<T>(a: (T, T)) -> T {
    a.0
}
const fn of_struct<T>(a: W<T>) -> T {
    a.0
}
const fn of_array<T>(a: [T; 2]) -> T {
    let [x, ..] = a;
    x
}
const fn of_option<T>(a: Option<T>) -> T {
    match a {
        Some(x) => x,
        None => panic!(),
    }
}
const fn whole<T>(a: (T, T)) -> (T, T) {
    let b = a;
    b
}
const fn in_variable<T>(a: T) -> T {
    let b = (a, 1);
    b.0
}
const fn two<T>(a: T, b: T, c: T) -> T {
    c
}

const TUPLE: D = {
    let v = (D(1), 2);
    v.0
};
const VARIANT: D = {
    let v = Some(D(1));
    match v {
        Some(x) => x,
        None => loop {},
    }
};
const VECTOR: usize = {
    let v = Vec::<u8>::new();
    v.len()
};
const FORGOTTEN: u8 = {
    let v = D(3);
    std::mem::forget(v);
    1
};
static VARIABLE: D = {
    let v = (1, D(3));
    v.1
};

fn main() {}
