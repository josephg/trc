// flags: -C panic=unwind
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
#[inline(never)] fn deep(n: u32, a: &[u32]) -> u32 { if n == 0 { a[a.len()] } else { deep(n - 1, a) + 1 } }
fn add(a: u8, b: u8) -> u8 { a + b }
struct Big([u64; 40]);
fn big(b: &Big, i: usize) -> f64 { let c = Big(b.0); let x = c.0[i] as f64; x * 2.0 }
fn floats(a: f64, n: u32) -> f64 { let b = a * 1.5; let r = deep(n, &[1]) as f64; a + b * r }
extern "C-unwind" fn through(n: u32) -> u32 { deep(n, &[]) }
fn main() {
    let r = catch_unwind(|| deep(5, &[1, 2])); println!("{}", r.is_err());
    let mut n = 7; let r = catch_unwind(AssertUnwindSafe(|| { n += 1; if n > 3 { panic!("no {n}"); } n })); println!("{} {n}", r.is_err());
    println!("{:?}", catch_unwind(|| add(200, 50)).ok());
    println!("{:?}", catch_unwind(|| add(200, 60)).ok());
    println!("{:?} {:?}", catch_unwind(|| big(&Big([3; 40]), 39)).ok(), catch_unwind(|| big(&Big([3; 40]), std::hint::black_box(40))).ok());
    let (a, b, c) = (std::hint::black_box(1.25f64), std::hint::black_box(2.5f64), std::hint::black_box(9u64));
    println!("{:?} {a} {b} {c}", catch_unwind(|| floats(2.0, 9)).ok());
    println!("{:?}", catch_unwind(|| { let x = catch_unwind(|| deep(1, &[])).is_err(); if x { deep(0, &[]) } else { 1 } }).ok());
    println!("{:?}", catch_unwind(|| through(3)).ok());
    let r = catch_unwind(|| resume_unwind(Box::new(5i32))); println!("{:?}", r.unwrap_err().downcast_ref::<i32>());
    let mut s = 0; for i in 0..1000u32 { s += catch_unwind(|| if i % 3 == 0 { resume_unwind(Box::new(i)) } else { i }).unwrap_or_else(|e| *e.downcast::<u32>().unwrap() * 2); } println!("{s}");
    deep(2, &[]);
}
