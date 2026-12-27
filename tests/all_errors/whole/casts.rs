#[derive(Clone, Copy)]
enum U { A, B }
enum F { A(u8), B }
struct S;
fn f(r: &u8, u: U, e: F, s: &str, p: *const u8, fp: fn(u8) -> u8, ru: &U) {
    let _ = *r as bool as u8;
    let _ = r as u8;
    let _ = r as bool;
    let _ = u as f32;
    let _ = u as bool;
    let _ = u as char;
    let _ = u as u8;
    let _ = ru as u8;
    let _ = e as u8;
    let _ = s as u32;
    let _ = s as String;
    let _ = s as bool;
    let _ = 'a' as String;
    let _ = p as f32;
    let _ = p as u8;
    let _ = p as char;
    let _ = fp as usize;
    let _ = fp as f32;
    let _ = 1i8 as char;
    let _ = true as char;
    let _ = S as u8;
    let _ = 5 as S;
    let _ = 5u8 as &u8;
    let _ = S as *const S;
    let _ = 1.0 as *const u8;
    let _ = 1 + 2 as bool as u8;
    let _ = (1 + 2) as bool;
    let _ = -1i32 as char;
    let _ = vec![1u8] as Vec<u16>;
    let _ = (1u8, 2u8) as (u16, u16);
    let _ = Some(1u8) as Option<u16>;
    let _ = || 1 as bool;
    let _ = r as *mut u8;
    let _ = 'a' as f64;
    let _ = 65u32 as char;
}
fn main() {}
