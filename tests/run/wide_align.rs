// 128-bit integers are aligned to 16 wherever they are.
extern "C" { fn putchar(c: i32) -> i32; }
fn leaf(a: u64) -> u64 { let x = a as u128; let p = &x as *const u128 as usize as u64; p % 16 }
fn leaf2(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64, i: u64, j: u64) -> u64 { let y = [a as u8, 1, 2]; let x = (b + c + d + e + f + g + h + i + j) as i128; let z = 5u8; let p = &x as *const i128 as usize as u64; let q = &y as *const [u8; 3] as usize; (p % 16) + (*&x as u64 + y[(q % 1) + 1] as u64 + *&z as u64) * 100 }
fn many(k: u32, x: &(u8, u128)) -> u64 { let t = (k as u8, x.1 + 1); let a = [t, t]; if k > 0 { many(k - 1, &t) + (&a[1].1 as *const u128 as usize as u64) % 16 } else { x.1 as u64 } }
static A: u8 = 1; static B: u128 = 2; static C: (u8, i128, u8) = (1, -2, 3); static D: [u128; 2] = [1, 2]; static E: u8 = 9;
#[repr(C)] struct S { a: u8, b: Option_, c: u8 } enum Option_ { N, S(u128) }
fn main() {
    let mut r = 0; r += leaf(5); r += leaf2(1, 2, 3, 4, 5, 6, 7, 8, 9, 10); r += many(5, &(1, 7));
    let s = S { a: 1, b: Option_::S(5), c: 2 }; if let Option_::S(v) = &s.b { r += (v as *const u128 as usize as u64) % 16 * 1000 + *v as u64; }
    r += (&B as *const u128 as usize as u64) % 16 + (&C.1 as *const i128 as usize as u64) % 16 + (&D[1] as *const u128 as usize as u64) % 16 + (A + E + s.a + s.c) as u64;
    r += (core::mem::size_of::<S>() + core::mem::size_of::<(u8, u128)>() * 10 + core::mem::size_of::<[i128; 3]>()) as u64;
    while r != 0 { unsafe { putchar(48 + (r % 10) as i32); } r /= 10; } unsafe { putchar(10); }
}
