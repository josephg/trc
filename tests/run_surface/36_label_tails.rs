// Temporaries of the last expression of labelled blocks: which live on, and that each is dropped once.
extern "C" { fn putchar(c: i32) -> i32; }
fn pc(c: u8) { unsafe { putchar(c as i32); } }
struct D(u8);
impl Drop for D { fn drop(&mut self) { pc(b'~'); pc(self.0); } }
impl D { fn r(&self) -> &u8 { &self.0 } }
fn c(b: bool) -> bool { b }
struct W<T>(T);
fn main() {
    { let x = { &D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = 'x: { &D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = { let y = 1; &D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = if c(true) { &D(b'1') } else { &D(b'2') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = { { &D(b'1') } }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = W({ &D(b'1') }); pc(b'k'); pc(x.0.0); pc(b'\n'); }
    { let x = (&D(b'1'), { &D(b'2') }); pc(b'k'); pc(x.0.0); pc(b'\n'); }
    { let x = unsafe { &D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = &{ D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = match c(true) { true => &D(b'1'), _ => &D(b'2') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { { let a = { let q = D(b'q'); *D(b'1').r() }; pc(a); } pc(b'\n'); }
    { let x = &'a: { D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = { let ref y = D(b'3'); pc(y.0); &D(b'1') }; let z = D(b'4'); pc(b'k'); pc(x.0); pc(b'\n'); }
    { for i in 0..2 { let x = { &D(b'0' + i) }; pc(x.0); if i == 0 { continue; } pc(b'c'); } pc(b'\n'); }
    { let x = 'x: { &D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = 'a: { if c(true) { break 'a &y; } &D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = 'a: { if c(false) { break 'a &y; } &D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = if c(true) { 'a: { if c(false) { break 'a &y; } &D(b'1') } } else { &D(b'2') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = if c(false) { 'a: { if c(false) { break 'a &y; } &D(b'1') } } else { 'b: { if c(true) { break 'b &y; } &D(b'2') } }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = match c(true) { true => 'a: { let _z = D(b'z'); if c(false) { break 'a &y; } &D(b'1') }, _ => &y }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = 'a: { 'b: { if c(true) { break 'a &y; } if c(false) { break 'b &y; } &D(b'1') } }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = 'a: { let r = 'b: { if c(false) { break 'a &y; } if c(false) { break 'b &y; } &D(b'1') }; pc(r.0); &D(b'2') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = { let _q = D(b'q'); 'b: { if c(false) { break 'b &y; } &D(b'1') } }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = W('a: { &D(b'1') }); pc(b'k'); pc(x.0.0); pc(b'\n'); }
    { let x = &('a: { D(b'1') }, 'b: { &D(b'2') }); pc(b'k'); pc(x.1.0); pc(b'\n'); }
    { let x = &'a: { if c(true) { break 'a D(b'0'); } D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = &'a: { if c(false) { break 'a D(b'0'); } D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { for i in 0..3 { let y = D(b'y'); let x = 'a: { if i == 1 { break 'a &y; } &D(b'0' + i) }; pc(x.0); if i == 1 { continue; } pc(b'c'); } pc(b'\n'); }
    { let x = 'a: { *D(b'1').r() }; pc(b'k'); pc(x); pc(b'\n'); }
    { let x = 'a: { *D(b'1').r() } + *D(b'2').r() - 48; pc(b'k'); pc(x); pc(b'\n'); }
    { let x = { *D(b'1').r() } + *D(b'2').r() - 48; pc(b'k'); pc(x); pc(b'\n'); }
    { pc('a: { let _q = D(b'q'); *D(b'1').r() }); pc(b'k'); pc(b'\n'); }
    { pc({ *D(b'1').r() }); pc(b'k'); pc(b'\n'); }
    { pc('a: { *D(b'1').r() }); pc(b'k'); pc(b'\n'); }
    { match 'a: { if c(false) { break 'a 0; } *D(b'1').r() } { x => pc(x) } pc(b'k'); pc(b'\n'); }
    { if let Some(x) = 'a: { Some(*D(b'1').r()) } { pc(x) } else { pc(b'n') } pc(b'k'); pc(b'\n'); }
    { if 'a: { *D(b'1').r() == b'1' } { pc(b't') } pc(b'k'); pc(b'\n'); }
    { let x = 'a: { let t = (D(b'1'), D(b'2')); if c(true) { break 'a t.0; } t.1 }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = 'a: { let t = (D(b'1'), D(b'2')); if c(false) { break 'a t.0; } t.1 }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = 'a: { if c(false) { break 'a 1u8; } 'b: { D(b'1'); break 'b; } let r = &D(b'2'); pc(r.0); 7 }; pc(b'k'); pc(x + b'0'); pc(b'\n'); }
    { let ref x = 'a: { D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let W(x) = 'a: { W(&D(b'1')) }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x: &D = 'a: { let k = c(true); if k { &D(b'1') } else { &D(b'2') } }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x; x = 'a: { 'b: { D(b'1') } }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let y = D(b'0'); let x = 'a: { if c(true) { break 'a &y; } else { break 'a &y; } }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = 'a: { #[allow(unused)] { &D(b'1') } }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = 'a: { &D(b'1') } as &D; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = 'a: { [&D(b'1'), &D(b'2')] }; pc(b'k'); pc(x[1].0); pc(b'\n'); }
    { let x = ['a: { &D(b'1') }, 'a: { &D(b'2') }]; pc(b'k'); pc(x[1].0); pc(b'\n'); }
    { macro_rules! m { ($l:lifetime $e:expr) => { $l: { $e } } } let x = m!('q &D(b'1')); pc(b'k'); pc(x.0); pc(b'\n'); }
    { macro_rules! m { ($b:block) => { 'c: $b } } fn _f() {} let x = { &D(b'1') }; pc(b'k'); pc(x.0); pc(b'\n'); }
    { let x = 'a: { if let Some(x) = W(D(b'1')).0.o() { x } else { b'n' } }; pc(b'k'); pc(x); trait O { fn o(&self) -> Option<u8>; } impl O for D { fn o(&self) -> Option<u8> { Some(self.0) } } pc(b'\n'); }
    { pc('a: { match *D(b'1').r() { x => x } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { match *D(b'1').r() { b'1' => { let _q = D(b'q'); *D(b'2').r() } x => x } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { let _q = D(b'q'); { let _r = D(b'r'); *D(b'1').r() } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { let _q = D(b'q'); 'b: { let _r = D(b'r'); if c(true) { break 'a b'0'; } if c(true) { break 'b b'7'; } *D(b'1').r() } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { let _q = D(b'q'); 'b: { let _r = D(b'r'); if c(false) { break 'a b'0'; } if c(true) { break 'b b'7'; } *D(b'1').r() } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { let _q = D(b'q'); 'b: { let _r = D(b'r'); if c(false) { break 'a b'0'; } if c(false) { break 'b b'7'; } *D(b'1').r() } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { *D(b'1').r() + if c(true) { break 'a b'0'; } else { 1 } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { *D(b'1').r() + if c(false) { break 'a b'0'; } else { 1 } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { *D(b'1').r() + 'b: { *D(b'2').r() - if c(true) { break 'a b'0'; } else { b'1' } } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { *D(b'1').r() + 'b: { *D(b'2').r() - if c(false) { break 'a b'0'; } else { b'1' } } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { *D(b'1').r() + 'b: { *D(b'2').r() - if c(true) { break 'b 2; } else { b'1' } } }); pc(b'k'); pc(b'\n'); }
    { pc('a: { (if c(true) { break 'a b'0'; } else { 1 }) + *D(b'1').r() }); pc(b'k'); pc(b'\n'); }
    { pc('a: { (if c(false) { break 'a b'0'; } else { 1 }) + *D(b'1').r() }); pc(b'k'); pc(b'\n'); }
    { fn f(b: bool) -> u8 { 'a: { *D(b'1').r() + if b { return b'r'; } else { 0 } } } pc(f(true)); pc(f(false)); pc(b'\n'); }
    { fn f(b: bool) -> u8 { 'a: { if b { break 'a b'z'; } *D(b'1').r() } } pc(f(true)); pc(f(false)); pc(b'\n'); }
    { fn f(b: bool) -> u8 { let _d = D(b'd'); 'a: { let _e = D(b'e'); if b { break 'a b'z'; } *D(b'1').r() } } pc(f(true)); pc(f(false)); pc(b'\n'); }
    { let f = |b: bool| 'a: { let _e = D(b'e'); if b { break 'a b'z'; } *D(b'1').r() }; pc(f(true)); pc(f(false)); pc(b'\n'); }
    { let s = (D(b'0'), 'a: { if c(true) { break 'a b'x'; } *D(b'1').r() }, D(b'2')); pc(s.1); pc(b'k'); pc(b'\n'); }
    { let s = (D(b'0'), 'a: { if c(false) { break 'a b'x'; } *D(b'1').r() }, D(b'2')); pc(s.1); pc(b'k'); pc(b'\n'); }
    { let s = W('a: { let q = D(b'q'); if c(true) { break 'a q; } D(*D(b'1').r()) }); pc(s.0.0); pc(b'k'); pc(b'\n'); }
    { let s = W('a: { let q = D(b'q'); if c(false) { break 'a q; } D(*D(b'1').r()) }); pc(s.0.0); pc(b'k'); pc(b'\n'); }
    { let v = c(true) && 'a: { *D(b'1').r() == b'1' } && *D(b'2').r() == b'2'; pc(b'0' + v as u8); pc(b'\n'); }
    { while 'a: { *D(b'1').r() == b'2' } {} pc(b'k'); pc(b'\n'); }
    { let _x = 'a: { 'b: { 'c: { &D(b'1') } } }; pc(b'k'); let _y = D(b'y'); pc(b'\n'); }
    { let x = 'a: { let k = 5; match k { 5 => { if c(true) { break 'a 3u8; } *D(b'1').r() } _ => 4 } }; pc(x + b'0'); pc(b'\n'); }
    { 'a: { D(b'1').r(); *D(b'2').r() }; pc(b'k'); pc(b'\n'); }
    { 'a: { pc(*D(b'2').r()) } pc(b'k'); pc(b'\n'); }
    { 'a: { pc(*D(b'2').r()) }; pc(b'k'); pc(b'\n'); }
    { let _ = 'a: { *D(b'2').r() }; pc(b'k'); pc(b'\n'); }
    { let x = 'a: { unsafe { *D(b'2').r() } }; pc(b'k'); pc(x); pc(b'\n'); }
    { 'l: for i in 0..4 { pc('a: { if i == 1 { break 'a b'x'; } if i == 2 { continue 'l; } if i == 3 { break 'l; } *D(b'0' + i).r() }); pc(b'k'); } pc(b'\n'); }
    { 'l: for i in 0..4 { pc('a: { *D(b'0' + i).r() + if i == 1 { break 'a b'x'; } else if i == 2 { continue 'l; } else if i == 3 { break 'l; } else { 0 } }); pc(b'k'); } pc(b'\n'); }
}
