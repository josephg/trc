struct P { x: u8 }
fn takes(v: Vec<u8>, n: usize) -> P { P { x: v.len() as u8 } }
fn main() {
    let p = P { x: 1, y: 2 };
    p.z;
    p.foo();
    p();
    let q = P {};
    q.z;
    let r = takes(vec![1]);
    r.z;
    let s: u8 = takes(vec![1]);
    s + 1;
}
