// `'a: { .. break 'a x .. }`
static mut LOG: u32 = 0;
struct D(u32); impl Drop for D { fn drop(&mut self) { unsafe { LOG = LOG * 10 + self.0; } } }
fn log() -> u32 { unsafe { let l = LOG; LOG = 0; l } }
fn pick(n: i32) -> i32 { let r = 'a: { if n > 10 { break 'a 1; } if n > 5 { break 'a 2 } n * 100 }; r + 1 }
fn unit(n: i32) -> i32 { let mut x = 0; 'a: { if n == 0 { break 'a; } x += 1; 'b: { if n == 1 { break 'b; } if n == 2 { break 'a; } x += 10; } x += 100; } x }
fn big(n: u8) -> [u64; 5] { 'big: { if n == 0 { break 'big [1; 5]; } let v = [n as u64; 5]; v } }
fn text(n: u8) -> &'static str { 'x: { match n { 0 => break 'x "zero", 1 => "one", _ => { let s = "many"; s } } } }
fn never(n: i32) -> i32 { 'a: { if n > 0 { return 5; } break 'a 6; } }
fn loops() -> i32 { let mut s = 0; 'o: for i in 0..10 { 'b: { if i == 3 { break 'b; } if i == 5 { continue 'o; } if i == 8 { break 'o; } for j in 0..i { if j == 2 { break 'b; } if j == 1 { continue; } s += 1; } s += 100; } s += 1000; } s }
fn drops(n: u32) -> D { let _a = D(1); 'a: { let _b = D(2); if n == 0 { break 'a D(3); } let c = D(4); if n == 1 { break 'a c; } let _d = D(5); D(6) } }
fn held(n: i32) -> Option<D> { 'a: { let d = D(7); if n == 0 { break 'a None; } Some(d) } }
fn same() -> i32 { 'a: { let x = 'a: { break 'a 3; }; x + 1 } }
fn closure() -> i32 { let f = |n: i32| 'a: { if n > 1 { break 'a n; } 0 }; f(5) + f(1) }
macro_rules! block { ($l:lifetime, $e:expr) => { $l: { if $e { break $l 1; } 2 } } }
fn infer(n: i32) -> Option<u8> { let x = 'a: { if n == 0 { break 'a None; } Some(3) }; x }
fn fn_like() -> fn(i32) -> i32 { let f: fn(i32) -> i32 = 'a: { if log() == 1 { break 'a pick; } unit }; f }
fn main() {
    assert!(pick(11) == 2 && pick(6) == 3 && pick(1) == 101);
    assert!(unit(0) == 0 && unit(1) == 101 && unit(2) == 1 && unit(3) == 111);
    assert!(big(0) == [1; 5] && big(9)[4] == 9 && text(0).len() == 4 && text(1) == "one" && text(2) == "many");
    assert!(never(1) == 5 && never(0) == 6 && loops() == 7305);
    { let d = drops(0); assert!(log() == 21 && d.0 == 3); } assert!(log() == 3);
    { let d = drops(1); assert!(log() == 21 && d.0 == 4); } assert!(log() == 4);
    { let d = drops(2); assert!(log() == 5421 && d.0 == 6); } assert!(log() == 6);
    assert!(held(0).is_none() && log() == 7); { let h = held(1); assert!(h.is_some() && log() == 0); } assert!(log() == 7);
    assert!(same() == 4 && closure() == 5 && block!('q, pick(1) > 5) == 1 && block!('q, false) == 2);
    assert!(infer(0).is_none() && infer(1) == Some(3) && fn_like()(3) == 111);
    let _x: () = 'a: { break 'a };
    let mut n = 0; 'a: { n += 1; if n < 0 { break 'a } } assert!(n == 1);
    let y = 1 + 'a: { if n == 1 { break 'a 4 } 5 } * 2; assert!(y == 9);
}
