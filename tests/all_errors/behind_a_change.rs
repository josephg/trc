// Errors of types behind one that is about what may be changed, and several of those.
use std::collections::HashMap;
use std::rc::Rc;

struct S {
    a: u8,
}

fn types_behind(m: &mut HashMap<&str, i32>) {
    m["b"] = 2;
    let _x: i32 = m.get("a");
}

fn several() {
    let mut m = HashMap::new();
    m.insert("a", 1);
    m["b"] = 2;
    m["c"] = 3;
}

fn of_reference(v: &Vec<u8>) {
    v[0] = 1;
    v.push(1);
    let _y: u8 = "a";
}

fn of_count(m: Rc<S>) {
    m.a = 1;
    let _x = &mut m.a;
}

fn of_text() {
    let s = String::new();
    s.push('a');
    s.pushh('b');
}

fn main() {
    types_behind(&mut HashMap::new());
    several();
    of_reference(&vec![1]);
    of_count(Rc::new(S { a: 1 }));
    of_text();
}
