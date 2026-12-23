// A place that is only borrowed is no part that is dropped on its own: if a drop panics while a panic goes up, what is behind it in the whole value is still dropped.
struct D(i32); impl Drop for D { fn drop(&mut self) { eprint!("{} ", self.0); if self.0 == 0 { std::panic::resume_unwind(Box::new(1)); } } }
struct P { a: D, b: D } struct G { x: (D, P), n: i32, y: D }
#[inline(never)] fn c() -> bool { std::hint::black_box(false) }
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let v = G { x: (D(1), P { a: D(2), b: D(0) }), n: 1, y: D(3) };
    if c() { let r = &v.x.1.a; eprint!("{} {}", r.0, v.n); drop(v); }
    panic!()
}
