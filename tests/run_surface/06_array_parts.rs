// Values with drop in arrays that patterns take apart: what goes when.
#![allow(dead_code, unused)]
extern "C" { fn putchar(c: i32) -> i32; }
fn w(c: u8) { unsafe { putchar(c as i32); } }
struct D(u8);
impl Drop for D { fn drop(&mut self) { w(b'a' + self.0); } }
struct W<T> { t: T, k: u8 }
enum O<T> { S(T), N }
fn mk(n: u8) -> [D; 6] { [D(n), D(n + 1), D(n + 2), D(n + 3), D(n + 4), D(n + 5)] }
fn eat<T>(_t: T) { w(b'!'); }
fn nl() { w(10); }
fn one(c: bool) { let x = mk(0); if c { let [_, a, ..] = x; w(b'<'); eat(a); } w(b'>'); }
fn two(c: u8) { let x = mk(0); match c { 0 => { let [a, .., b] = x; w(b'-'); } 1 => { let [.., a, _] = x; w(b'-'); } 2 => { let [_, r @ .., _, _] = x; w(b'-'); eat(r); } 3 => { let [r @ ..] = x; w(b'-'); } _ => {} } w(b'>'); }
fn refs() { let x = mk(0); let [ref a, .., ref b] = x; w(b'0' + a.0 + b.0); let [_, ref m @ .., _] = x; w(b'0' + m[1].0 + m.len() as u8); }
fn mixed() { let x = mk(0); let [_, _, c, _, ref e, _] = x; w(b'0' + e.0); eat(c); }
fn guard(n: u8) { let x = [D(n), D(1), D(2)]; match x { [a, ..] if a.0 == 5 => { w(b'A'); } [_, b, _] if b.0 == 9 => { w(b'B'); } [D(3), r @ ..] => { w(b'C'); eat(r); } [.., z] => { w(b'Z'); } } w(b'>'); }
fn alt(n: u8) { let x = [O::S(D(n)), O::N, O::S(D(7))]; if let [O::S(a), O::N, _] | [_, O::S(a), _] = x { w(b'.'); eat(a); } w(b'>'); }
fn alt2(p: bool) { let x = [(p, D(1), D(2)), (p, D(3), D(4))]; let [(true, a, _) | (false, _, a), ..] = x; w(b'-'); }
fn deep() { let x = [[D(0), D(1)], [D(2), D(3)], [D(4), D(5)]]; let [_, [a, _], q] = x; w(b'-'); eat(a); }
fn gen<T>(x: [T; 4]) { let [_, a, r @ ..] = x; w(b'-'); eat(a); w(b'='); }
fn gen1<T>(x: [T; 4], c: bool) -> O<T> { if c { let [.., l] = x; return O::S(l); } O::N }
fn clo() { let x = mk(0); let f = move || { let [a, _, b, ..] = x; w(b'c'); eat(b); }; w(b'k'); f(); w(b'>'); }
fn clo2(c: bool) { let x = mk(0); let f = || { let [a, .., b] = x; w(b'c'); }; if c { f(); } w(b'>'); }
fn clo3() { let x = mk(0); let f = || { let [a, .., b] = &x; w(b'0' + a.0 + b.0); }; f(); f(); w(b'>'); }
fn par([a, .., b]: [D; 6], (.., c): (D, D, D)) { w(b'p'); }
fn lup() { let mut i = 0; while i < 3 { let x = mk(i); let [_, a, ..] = x; if i == 1 { i += 1; continue; } eat(a); i += 1; } }
fn whole() { let x = W { t: mk(0), k: 1 }; let W { t: [a, r @ .., _], .. } = x; w(b'-'); eat(r); }
fn letelse(n: u8) { let x = [O::S(D(n)), O::N]; let [O::S(a), O::N] = x else { w(b'e'); return }; w(b'-'); }
fn letelse2(n: bool) { let x = [if n { O::S(D(1)) } else { O::N }, O::S(D(2))]; let [O::S(a), _] = x else { w(b'e'); return }; w(b'-'); }
fn temp() { let [a, _] = [D(1), D(2)]; w(b'-'); let [_, ref b] = [D(3), D(4)]; w(b'-'); match [D(5), D(6)] { [_, c] => w(b'm') } w(b'>'); }
fn main() {
    one(true); nl(); one(false); nl(); two(0); nl(); two(1); nl(); two(2); nl(); two(3); nl(); two(4); nl(); refs(); nl(); mixed(); nl();
    guard(5); nl(); guard(3); nl(); guard(4); nl(); alt(1); nl(); alt2(true); nl(); alt2(false); nl(); deep(); nl();
    gen([D(0), D(1), D(2), D(3)]); nl(); gen([1, 2, 3, 4]); nl(); gen1([D(0), D(1), D(2), D(3)], true); nl(); gen1([D(0), D(1), D(2), D(3)], false); nl();
    clo(); nl(); clo2(true); nl(); clo2(false); nl(); clo3(); nl(); par(mk(0), (D(10), D(11), D(12))); nl(); lup(); nl(); whole(); nl(); letelse(4); nl(); letelse2(true); nl(); letelse2(false); nl(); temp(); nl();
}
