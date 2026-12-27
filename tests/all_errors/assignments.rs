// The places of an assignment as a value, the parts of `(a, b) = ..`, fields without a value of their own.
struct Colour {
    r: u8,
    g: u8,
    b: u8,
}
fn conditions(mut x: u8, y: u8) {
    if x = y {}
    while x = 3 {}
    let v = vec![1, 2, 3];
    for i in 0..v.len() {
        if v[i] = 2 {}
    }
    if (x = 1) {}
    let c = || if x = 3 {};
}
fn values(mut p: u8, q: &mut u8) {
    p = "a";
    *q = "a";
    let mut s = String::new();
    s = ();
    let mut t: u16 = 1;
    t = "a";
    let mut n =
        1u8;
    n = "a";
    let mut c = Colour { r: 1, g: 2, b: 3 };
    c.r = "a";
    let mut w = vec![1u8];
    w[0] = "a";
    for i in 0..3 {
        i = "a";
    }
    let z: u8 = p = 1;
}
fn parts() {
    let (r, g, b) = ("b", "a", 'c');
    let c = Colour { r, g, b };
    let (mut p, mut q): (u8, u8);
    (p, q) = (1u16, "a");
    (p, _, q) = (1, 2);
    [p, q] = [1u8, 2, 3];
    [p, q, _, ..] = [1u8, 2];
    let d: u8 = 'a';
}
fn main() {}
