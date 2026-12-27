// flags: -O
// Branches that are never taken read and write a value as one that is longer. The programs of others do so with
// `transmute_copy`, for a type that they know at that point.
use std::any::TypeId;
use std::hint::black_box;
use std::mem::{size_of, transmute_copy};
use std::ptr;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Long([u64; 5]);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Short(u64, u32);

enum Flavor<T> {
    Kept(T),
    Clock(Short),
}

fn now(n: u64) -> Result<Short, u8> {
    if n > 100 { Err(n as u8) } else { Ok(Short(n, 7)) }
}

impl<T: Copy + 'static> Flavor<T> {
    /// `Clock` is made for `T = Short` only.
    fn get(&self) -> Result<T, u8> {
        match self {
            Flavor::Kept(x) => Ok(*x),
            Flavor::Clock(s) => {
                let msg = now(s.0);
                unsafe { transmute_copy::<Result<Short, u8>, Result<T, u8>>(&msg) }
            }
        }
    }
}

fn direct(short: bool, n: u64) -> Long {
    let s = Short(n, 1);
    if short {
        return Long([s.0, s.1 as u64, 0, 0, 0]);
    }
    unsafe { *(&s as *const Short as *const Long) }
}

fn written(short: bool, n: u64) -> Short {
    let mut s = Short(n, 1);
    let p = &raw mut s;
    if short {
        unsafe { *p = Short(n + 1, 2) };
    } else {
        unsafe { *(p as *mut Long) = Long([n; 5]) };
    }
    s
}

fn cleared(short: bool, n: u64) -> Short {
    let mut s = Short(n, 1);
    let count = if short { 1 } else { 5 };
    if short {
        unsafe { ptr::write_bytes(&mut s, 0, count) };
    } else {
        unsafe { ptr::write_bytes(&mut s as *mut Short as *mut Long, 0, 1) };
    }
    s
}

#[inline(always)]
fn sum(l: Long) -> u64 {
    l.0.iter().sum()
}

fn handed(short: bool, n: u64) -> u64 {
    let s = Short(n, 1);
    if short { s.0 } else { sum(unsafe { ptr::read(&s as *const Short as *const Long) }) }
}

/// Through a pointer that lies in a variable, and by the type.
fn by_type<T: 'static>(n: u64) -> Option<T> {
    let s = Short(n, 3);
    let p = ptr::from_ref(&s).cast::<T>();
    let same = black_box(TypeId::of::<T>()) == TypeId::of::<Short>();
    same.then(|| unsafe { p.read() })
}

fn main() {
    let short = black_box(true);
    println!("{:?} {:?}", Flavor::Clock::<Short>(Short(5, 0)).get(), Flavor::Clock::<Short>(Short(105, 0)).get());
    println!("{:?} {:?}", Flavor::Kept(Long([1; 5])).get(), Flavor::Kept(black_box(Short(8, 8))).get());
    let long: Flavor<Long> = if short { Flavor::Kept(Long([2; 5])) } else { Flavor::Clock(Short(1, 1)) };
    println!("{:?}", long.get());
    println!("{:?} {:?} {:?}", direct(short, 4), written(short, 5), cleared(short, 6));
    println!("{} {:?} {:?}", handed(short, 7), by_type::<Short>(8), by_type::<Long>(9));
    assert!(size_of::<Long>() > size_of::<Short>());
}
