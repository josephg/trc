// Parts of a variable that have no size and share an address, with and without a `drop`.
#![allow(warnings)]
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("d{}", self.0) } } struct Z; impl Drop for Z { fn drop(&mut self) { println!("Z") } } struct Y; impl Drop for Y { fn drop(&mut self) { println!("Y") } }
fn t() -> bool { true }
mod p0 { use super::*; pub fn main() { let s = [Z, Z]; let c = || { let [_, b] = s; println!("in"); }; c(); println!("end"); } }
mod p1 { use super::*; pub fn main() { let s = [Z, Z]; let c = || { let [a, b] = s; println!("in"); }; c(); println!("end"); } }
mod p2 { use super::*; pub fn main() { let s = [Z, Z, Z]; let c = || { let [a, r @ ..] = s; println!("in"); drop(a); println!("in"); }; c(); println!("end"); } }
mod p3 { use super::*; pub fn main() { let s = (Z, Z); let c = || { let b = s.1; let a = s.0; println!("in"); }; c(); println!("end"); } }
mod p4 { use super::*; pub fn main() { let s = (Z, Y); let c = || { let b = s.1; let a = s.0; println!("in"); }; c(); println!("end"); } }
mod p5 { use super::*; pub fn main() { let s = (Z, Y, D(1)); let c = || { let b = s.1; println!("in"); }; c(); println!("end"); } }
mod p6 { use super::*; pub fn main() { let s = ((Z, Z), D(1)); let c = || { if t() { drop(s.0); } else { drop(s.0.1); } println!("in"); }; c(); println!("end"); } }
mod p7 { use super::*; struct P { a: [Z; 2], b: Y } pub fn main() { let p = P { a: [Z, Z], b: Y }; let c = move || { let _ = &p.a; let q = p.b; println!("in"); }; c(); println!("end"); } }
mod p8 { use super::*; pub fn main() { let s = "abc"; let u = &s; let c = || u == &"abc"; println!("{} {}", size_of_val(&c), c()); let c = || *u == "abc"; println!("{} {}", size_of_val(&c), c()); let c = || **u == *"abc"; println!("{} {}", size_of_val(&c), c()); let o = Some(s); let c = || o == Some("abc"); println!("{} {}", size_of_val(&c), c()); let v: &[u8] = &[1]; let c = || v == [1]; println!("{} {}", size_of_val(&c), c()); let c = || v == &[1]; println!("{} {}", size_of_val(&c), c()); } }
mod p9 { use super::*; pub fn main() { let s = [Z, Z, Z]; let [a, r @ ..] = s; println!("in"); drop(a); println!("in"); } }
mod p10 { use super::*; pub fn main() { let s = [D(1), D(2), D(3)]; let c = || { let [a, r @ ..] = s; println!("in"); drop(a); println!("in"); }; c(); println!("end"); } }
mod p11 { use super::*; pub fn main() { let s = [D(1), D(2), D(3)]; let c = || { let [r @ .., _] = s; println!("in"); }; c(); println!("end"); } }
mod p12 { use super::*; pub fn main() { let s = [D(1), D(2), D(3)]; let c = move || { let [_, r @ .., a] = s; println!("in"); r.len() }; println!("{}", c()); println!("end"); } }
mod p13 { use super::*; pub fn main() { let s = (Z, 5u32); let c = move || { let n = s.1; let z = s.0; println!("in {n}"); }; println!("{}", size_of_val(&c)); c(); println!("end"); } }
mod p14 { use super::*; pub fn main() { let s = (Z, D(5)); let c = move || { let z = s.0; let n = s.1; println!("in"); }; println!("{}", size_of_val(&c)); c(); println!("end"); } }
mod p15 { use super::*; pub fn main() { let s = (Z, D(5), Y); let c = move || { let z = s.2; println!("in {}", s.1.0); }; println!("{}", size_of_val(&c)); c(); println!("end"); } }
mod p16 { use super::*; struct S(D, Z); pub fn main() { let s = S(D(1), Z); let c = move || { let q = &s.1; let z = s.0; println!("in"); }; println!("{}", size_of_val(&c)); c(); println!("end"); } }
mod p17 { use super::*; struct S(D, Z); pub fn main() { let s = (S(D(1), Z), Y); let c = move || { let q = &s.0.1; let z = s.0; let y = &s.1; println!("in"); }; println!("{}", size_of_val(&c)); c(); println!("end"); } }
mod p18 { use super::*; struct G<T>(T, Z); fn f<T>(g: (G<T>, Y)) { let c = move || { let q = &g.0.1; let z = &g.0; println!("in"); }; c(); println!("m"); drop(c); println!("end"); } pub fn main() { f((G(D(1), Z), Y)); f((G(Z, Z), Y)); } }
mod p19 { use super::*; struct G<T>(T, Z); fn f<T>(g: (G<T>, Y)) { let c = move || { let q = g.0.1; println!("in"); }; c(); println!("end"); } pub fn main() { f((G(D(1), Z), Y)); f((G(Z, Z), Y)); } }
mod p20 { use super::*; struct G<T>(T, Z); fn f<T>(g: (G<T>, Y)) { let c = move || { let q = g.0.1; let r = g.1; println!("in"); let t = g.0.0; }; c(); println!("end"); } pub fn main() { f((G(D(1), Z), Y)); f((G(Z, Z), Y)); } }
fn main() { println!("0"); p0::main(); println!("1"); p1::main(); println!("2"); p2::main(); println!("3"); p3::main(); println!("4"); p4::main(); println!("5"); p5::main(); println!("6"); p6::main(); println!("7"); p7::main(); println!("8"); p8::main(); println!("9"); p9::main(); println!("10"); p10::main(); println!("11"); p11::main(); println!("12"); p12::main(); println!("13"); p13::main(); println!("14"); p14::main(); println!("15"); p15::main(); println!("16"); p16::main(); println!("17"); p17::main(); println!("18"); p18::main(); println!("19"); p19::main(); println!("20"); p20::main(); }
