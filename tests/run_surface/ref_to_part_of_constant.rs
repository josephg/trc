// A `ref` binding to an element or a field of a constant: that is there for ever, whatever the index.
struct P { n: i32, l: [i32; 2] }
const P: P = P { n: 4, l: [5, 6] };
const K: i32 = 5;
const KA: [i32; 2] = [1, 2];
fn a() -> &'static i32 { let ref x = KA[1]; x }
fn b() -> &'static i32 { match KA[1] { ref x => x } }
fn c() -> &'static i32 { match [1, K][1] { ref x => x } }
fn d() -> &'static i32 { if let ref x = (P.n) { x } else { &1 } }
fn e() -> &'static i32 { let ref x = P.l[0]; x }
fn f(i: usize) -> &'static i32 { let ref x = KA[i]; x }
fn g(i: usize) -> &'static i32 { match [1, K][i] { ref x => x } }
fn h() -> &'static [i32] { match KA[..] { ref x => x } }
fn i(i: usize) -> &'static i32 { &([1, 2, K][i]) }
fn j(i: usize) -> &'static i32 { match ([5; 3][K as usize - i]) { ref x => x } }
fn main() {
    assert_eq!([a(), b(), c(), d(), e(), f(0), g(1), i(2), j(3)], [&2, &2, &5, &4, &5, &1, &5, &5, &5]);
    assert_eq!(h(), [1, 2]);
}
