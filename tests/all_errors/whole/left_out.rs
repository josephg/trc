#![allow(dead_code)]
enum E {
    A,
    B(u8),
    C { x: u8, y: bool },
    D(Box<E>),
}
struct S {
    a: bool,
    b: u8,
}
enum Void {}
fn enums(e: E, r: &E, m: &mut Option<E>, s: S, t: (bool, bool)) {
    match e {
        E::A => {}
    }
    match e {
        E::A => {}
        E::B(1) => {}
        E::C { x: 1, y: true } => {}
        E::D(_) => {}
    }
    match r {
        E::A | E::B(_) => 1,
        E::C { x: 0..=5, .. } => 2,
    };
    match s {
        S { a: true, .. } => {}
    }
    match t {
        (true, true) => {}
        (false, _) => {}
    }
    match e {}
}
fn nothing(s: S) {
    match s {}
}
fn e_is() -> bool {
    true
}
fn numbers(a: u8, b: i64, c: usize, d: isize, e: char, f: u128, g: f64, h: i128) {
    match a {
        0..=9 => {}
        20.. => {}
    }
    match b {
        i64::MIN..=-1 => {}
        1.. => {}
    }
    match c {
        0..=100 => {}
    }
    match c {
        0..=0xffff_ffff_ffff_ffff => {}
    }
    match d {
        0 => {}
    }
    match e {
        'a'..='z' => {}
        'A'..='Z' => {}
    }
    match f {
        0 => {}
        5..=10 => {}
    }
    match g {
        1.0 => {}
    }
    match h {
        0 => {}
    }
    match a {
        x if x > 5 => {}
        x if x <= 5 => {}
    }
}
fn slices(a: &[u8], b: [bool; 3], c: &str, d: &[Option<u8>], e: Vec<u8>, f: Result<u8, String>) {
    match a {
        [] => {}
        [x] => {}
    }
    match a {
        [1, ..] => {}
        [.., 2] => {}
    }
    match b {
        [true, ..] => {}
    }
    match b {
        [true, _, false] => {}
    }
    match c {
        "a" => {}
        "b" => {}
    }
    match d {
        [Some(_), rest @ ..] => {}
    }
    match e.as_slice() {
        [first, .., last] => {}
    }
    match (f, a.len()) {
        (Ok(_), 0) => {}
        (Err(_), 1..) => {}
    }
}
fn empties(a: &Void, b: Result<u8, Void>, c: &Result<u8, Void>, d: Option<Void>) {
    match a {}
}
fn main() {}
