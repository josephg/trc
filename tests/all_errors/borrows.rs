// The borrow checker tells all that it finds in a body, but nothing beside an error of types.
struct S {
    a: String,
    b: String,
}

impl Drop for S {
    fn drop(&mut self) {}
}

fn several(mut v: Vec<u8>, s: String, t: S) {
    let first = &v[0];
    v.push(1);
    drop(first);
    drop(s);
    drop(s);
    drop(s);
    let x: u8;
    drop(x);
    let y = 1;
    y = 2;
    match t {
        S { a: _a, b: _b } => {}
    }
    let r;
    {
        let z = 1;
        r = &z;
    }
    drop(r);
    drop(y);
}

fn with_type_error(s: String) {
    drop(s);
    drop(s);
    let _: u8 = "x";
}

fn guard(s: Option<String>) -> String {
    match s {
        Some(v) if { drop(v); true } => v,
        _ => String::new(),
    }
}

fn main() {
    several(vec![], String::new(), S { a: String::new(), b: String::new() });
    with_type_error(String::new());
    guard(None);
}
