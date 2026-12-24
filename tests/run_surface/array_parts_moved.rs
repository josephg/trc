// What a pattern moves out of an array, some of its elements or a run of them, leaves the rest usable.
#![allow(warnings)]
struct D(u32);
impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
fn n(k: u32) -> [D; 4] { [D(k), D(k + 1), D(k + 2), D(k + 3)] }
fn f0(mut l: [D; 4], c: bool) { let [a, .., b] = l; drop(a); drop(b); }
fn f1(mut l: [D; 4], c: bool) { let [a, .., _] = l; let [_, r @ ..] = l; drop(r); }
fn f2(mut l: [D; 4], c: bool) { let [_, r @ ..] = l; let [a, ..] = l; drop(a); }
fn f3(mut l: [D; 4], c: bool) { let [_, _, r @ ..] = l; let [a, b, ..] = l; drop(a); drop(b); }
fn f4(mut l: [D; 4], c: bool) { let [_, _, r @ ..] = l; let [s @ .., _, _] = l; drop(s); }
fn f5(mut l: [D; 4], c: bool) { let [_, _, r @ ..] = l; let [ref s @ .., _, _] = l; drop(s); }
fn f6(mut l: [D; 4], c: bool) { let [_, r @ ..] = l; l = n(10); drop(l); }
fn f7(mut l: [D; 4], c: bool) { let [a, r @ .., b] = l; drop(a); drop(b); drop(r); }
fn f8(mut l: [D; 4], c: bool) { let [_, r @ .., _] = l; let [a, .., b] = l; drop(a); drop(b); }
fn f9(mut l: [D; 4], c: bool) { let [_, _, _, _, r @ ..] = l; let [e, f, g, h] = l; }
fn f10(mut l: [D; 4], c: bool) { let [_, _, _, _, r @ ..] = l; drop(l); }
fn f11(mut l: [D; 4], c: bool) { let [_, _, _, _, r @ ..] = l; let [s @ ..] = l; }
fn f12(mut l: [D; 4], c: bool) { let [r @ ..] = l; let [_, _, ..] = l; }
fn f13(mut l: [D; 4], c: bool) { if c { let [_, r @ ..] = l; } let [a, ..] = l; drop(a); }
fn f14(mut l: [D; 4], c: bool) { if c { let [a, ..] = l; } else { let [.., b] = l; } let [_, s @ .., _] = l; drop(s); }
fn f15(mut l: [D; 4], c: bool) { for _ in 0..2 { let [_, r @ ..] = l; l = n(10); } }
fn f16(mut l: [D; 4], c: bool) { match l { [a, ..] if c => drop(a), [_, r @ ..] => drop(r) }  }
fn f17(mut l: [D; 4], c: bool) { let f = || { let [_, r @ ..] = l; }; f(); }
fn f18(mut l: [D; 4], c: bool) { let f = || { let [_, r @ ..] = &l; }; f(); f(); }
fn f19(mut l: [D; 4], c: bool) { let [_, r @ ..] = &l; let [a, ..] = l; drop(a); }
fn f20(mut l: [D; 4], c: bool) { let m = [[n(10), n(10)], [n(10), n(10)]]; let [[x, ..], ..] = m; let [_, r @ ..] = m; drop(r); }
fn f21(mut l: [D; 4], c: bool) { let m = [[n(10), n(10)], [n(10), n(10)]]; let [r @ .., _] = m; let [.., [x, ..]] = m; drop(x); }
fn f22(mut l: [D; 4], c: bool) { let m = [[n(10), n(10)], [n(10), n(10)]]; let [.., [x, _]] = m; let [.., [_, y @ ..]] = m; drop(y); }
fn f23(mut l: [D; 4], c: bool) { let p = [(n(10), n(10)), (n(10), n(10))]; let [(a, _), ..] = p; let [_, r @ ..] = p; drop(r); }
fn f24(mut l: [D; 4], c: bool) { let p = [(n(10), n(10)), (n(10), n(10))]; let [(a, _), ..] = p; let [(_, b), ..] = p; drop(b); }
fn f25(mut l: [D; 4], c: bool) { let p = [(1u8, n(10)), (2, n(10))]; let [(_, b), ..] = p; let [(a, _), ..] = p; drop(a); }
fn f26(mut l: [D; 4], c: bool) { let b = Box::new(l); let [_, r @ ..] = *b; let [a, ..] = *b; drop(a); }
fn f27(mut l: [D; 4], c: bool) { let b = &l; let [_, r @ ..] = b; drop(r); drop(l); }
fn f28(mut l: [D; 4], c: bool) { let q = [1u8, 2, 3]; let [_, r @ ..] = q; let [_, s @ ..] = q; drop(q); }
fn f29(mut l: [D; 4], c: bool) { let [_, ref mut r @ ..] = l; r[0] = D(99); }
fn f30(mut l: [D; 4], c: bool) { let k = n(10); let [_, mut r @ ..] = k; r[0] = D(99); drop(r); }
fn f31(mut l: [D; 4], c: bool) { let s: &[D] = &l; let [_, r @ ..] = s else { return }; let [a, ..] = s else { return }; drop(r); drop(a); }
fn f32(mut l: [D; 4], c: bool) { let v: &[D] = &l; let [_, ref r @ ..] = *v else { return }; drop(r); }
fn main() {
    for c in [false, true] { f0(n(0), c); println!(); }
    for c in [false, true] { f1(n(0), c); println!(); }
    for c in [false, true] { f2(n(0), c); println!(); }
    for c in [false, true] { f3(n(0), c); println!(); }
    for c in [false, true] { f4(n(0), c); println!(); }
    for c in [false, true] { f5(n(0), c); println!(); }
    for c in [false, true] { f6(n(0), c); println!(); }
    for c in [false, true] { f7(n(0), c); println!(); }
    for c in [false, true] { f8(n(0), c); println!(); }
    for c in [false, true] { f9(n(0), c); println!(); }
    for c in [false, true] { f10(n(0), c); println!(); }
    for c in [false, true] { f11(n(0), c); println!(); }
    for c in [false, true] { f12(n(0), c); println!(); }
    for c in [false, true] { f13(n(0), c); println!(); }
    for c in [false, true] { f14(n(0), c); println!(); }
    for c in [false, true] { f15(n(0), c); println!(); }
    for c in [false, true] { f16(n(0), c); println!(); }
    for c in [false, true] { f17(n(0), c); println!(); }
    for c in [false, true] { f18(n(0), c); println!(); }
    for c in [false, true] { f19(n(0), c); println!(); }
    for c in [false, true] { f20(n(0), c); println!(); }
    for c in [false, true] { f21(n(0), c); println!(); }
    for c in [false, true] { f22(n(0), c); println!(); }
    for c in [false, true] { f23(n(0), c); println!(); }
    for c in [false, true] { f24(n(0), c); println!(); }
    for c in [false, true] { f25(n(0), c); println!(); }
    for c in [false, true] { f26(n(0), c); println!(); }
    for c in [false, true] { f27(n(0), c); println!(); }
    for c in [false, true] { f28(n(0), c); println!(); }
    for c in [false, true] { f29(n(0), c); println!(); }
    for c in [false, true] { f30(n(0), c); println!(); }
    for c in [false, true] { f31(n(0), c); println!(); }
    for c in [false, true] { f32(n(0), c); println!(); }
}
