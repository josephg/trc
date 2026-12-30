// edition: 2024
// Named constants in patterns: which arms are enough hangs on their values.
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum K { A, B(u8), C { x: i32 } }
const KA: K = K::A; const KB: K = K::B(3); const T: (bool, i8) = (true, -1);
const LO: u8 = 10; const HI: u8 = 20; const S: &str = "hi"; const AR: [u8; 2] = [1, 2];
const YES: bool = true; const NO: bool = false;
fn k(k: K) -> u32 { match k { KA => 1, KB => 2, K::B(_) => 3, K::C { x: i32::MIN..=0 } => 4, K::C { .. } => 5 } }
fn b(b: bool) -> u32 { match b { YES => 1, NO => 2 } }
fn r(x: u8) -> u32 { match x { 0..LO => 0, LO..=HI => 1, _ => 2 } }
fn t(x: (bool, i8)) -> u32 { match x { T => 1, (false, _) => 2, (true, _) => 3 } }
fn s(x: &str) -> u32 { match x { S => 1, _ => 2 } }
fn a(x: [u8; 2]) -> u32 { match x { AR => 1, _ => 2 } }
fn main() {
    println!("{} {} {} {} {}", k(K::A), k(K::B(3)), k(K::B(4)), k(K::C { x: -4 }), k(K::C { x: 4 }));
    println!("{} {} {} {} {}", b(true), b(false), r(3), r(20), r(21));
    println!("{} {} {}", t((true, -1)), t((false, 3)), t((true, 3)));
    println!("{} {} {} {}", s("hi"), s("ho"), a([1, 2]), a([2, 2]));
}
