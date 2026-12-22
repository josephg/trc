extern "C" { fn putchar(c: i32) -> i32; }
fn b(s: &[u8]) { let mut i = 0; while i < s.len() { let h = |d: u8| unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); }; h(s[i] >> 4); h(s[i] & 15); i += 1; } unsafe { putchar(10); } }
fn p(s: &str) { b(s.as_bytes()); }
fn n(x: u32) { let l = [(x >> 24) as u8, (x >> 16) as u8, (x >> 8) as u8, x as u8]; b(&l); }

mod r#match { pub const r#fn: u32 = 7; pub struct r#struct { pub r#type: u32, pub ok: u32 } }
macro_rules! r#try { ($r#a:ident) => { $r#a + 1 } }
fn r#loop<'r#if>(x: &'r#if u32) -> u32 { let r#in = *x; r#in * 2 }
struct Größe { höhe: u32, 幅: u32 }
impl Größe { fn fläche(&self) -> u32 { self.höhe * self.幅 } }
// The same name in two forms: composed and not.
const café: u32 = 11;
fn cafes() -> u32 { café }
const 가: u32 = 5; const ẛ̣: u32 = 6;
fn hangul() -> u32 { 가 + ẛ̣ }
fn main() {
    let r#x = 3; n(x); n(r#match::r#fn); let s = r#match::r#struct { r#type: 1, r#ok: 2 }; n(s.r#type + s.ok);
    n(r#loop(&4)); let v = 9; n(r#try!(v)); p(stringify!(r#match)); p(stringify!(größe));
    let g = Größe { höhe: 6, 幅: 7 }; n(g.fläche()); n(cafes()); n(hangul());
    let é = 'é'; n(é as u32); 'außen: loop { loop { break 'außen; } } let αβγ1 = |δ: u32| δ + 1; n(αβγ1(1));
}
fn life<'été>(x: &'été u32) -> &'été u32 { x }
