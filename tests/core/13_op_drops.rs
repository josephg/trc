// Operators with temporaries that are dropped, and with ways out.
use std::ops::*;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
struct D(u8); impl Drop for D { fn drop(&mut self) { p(self.0); } }
fn d(c: u8) -> D { p(b'+'); p(c); D(c) }
struct W(i32, D);
impl AddAssign<D> for W { fn add_assign(&mut self, r: D) { self.0 += r.0 as i32; p(b'='); } }
impl<'a> AddAssign<&'a D> for W { fn add_assign(&mut self, r: &D) { self.0 += r.0 as i32; p(b'~'); } }
impl Index<D> for W { type Output = W; fn index(&self, _i: D) -> &W { p(b'i'); self } }
impl IndexMut<D> for W { fn index_mut(&mut self, _i: D) -> &mut W { p(b'I'); self } }
impl Add<D> for D { type Output = D; fn add(self, r: D) -> D { D(self.0 + r.0 - b'0') } }
fn one(w: &mut W, _k: D) -> &mut W { p(b'o'); w }
fn e(b: bool) -> Option<D> { if b { Some(d(b'e')) } else { None } }
fn part(w: &mut W, b: bool) -> Option<()> { w[d(b'1')] += e(b)?; p(b'k'); *one(w, d(b'2')) += &e(b)?; Some(()) }
fn n() { p(10); }
fn main() {
    let mut w = W(0, D(b'w'));
    w += d(b'a'); n();
    w += &d(b'a'); n();
    *one(&mut w, d(b'x')) += d(b'y'); n();
    *one(&mut w, d(b'x')) += &d(b'y'); n();
    w[d(b'1')] += d(b'2'); n();
    w[d(b'1')][d(b'2')] += d(b'3') + d(b'1'); n();
    part(&mut w, true); n(); part(&mut w, false); n();
    let v = d(b'v'); w += v; n();
    let v = d(b'v'); w += { p(b'.'); v }; n();
    let mut i = 5; { let _k = d(b'k'); *{ let _t = d(b't'); &mut i } += { let _u = d(b'u'); 5 }; } p(b'0' + i as u8 % 10); n();
    let mut i = 5; let f = 3; *{ let _t = d(b't'); &mut i } += { let _u = d(b'u'); &f }; p(b'0' + i as u8); n();
    let mut l = 0; loop { w[d(b'1')] += { l += 1; if l == 2 { break; } d(b'2') }; } n();
}
