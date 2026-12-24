// edition: 2024
// What lints find in the arguments of macros is allowed where a fn, a statement or a module says so. Macros after it use the same room for their expansions.
use std::{mem::{self, ManuallyDrop}, sync::Mutex};
static mut COUNT: u32 = 1;
static mut LIST: [u32; 3] = [1, 2, 3];
static LOCK: Mutex<u32> = Mutex::new(1);
macro_rules! own { ($($e:expr),*) => { { $(let _ = &$e;)* } } }
macro_rules! show { ($($t:tt)*) => { println!("{:?}", ($($t)*)) } }
macro_rules! twice { ($e:expr) => { own!($e, 1); show!($e) } }

#[allow(static_mut_refs, dangerous_implicit_autorefs)]
fn by_fn(p: *const Vec<u8>) {
    unsafe {
        println!("{:?} {} {}", &COUNT, LIST.len(), (*p).len());
        println!("{:?}", vec![LIST.len(), (*p).len()]);
        own!(LIST.len(), (*p).len());
        twice!(LIST.len());
        assert!(LIST.len() == 3, "{:?}", &COUNT);
        let s = &LIST[1..];
        println!("{s:?}");
    }
}
fn by_statement(a: &u8) {
    #[allow(static_mut_refs)] { println!("{}", unsafe { LIST.len() }); }
    #[allow(static_mut_refs)] let n = format!("{} {}", 1, unsafe { LIST.len() });
    #[allow(invalid_reference_casting)] if *a > 9 { println!("{:?}", unsafe { *(a as *const u8 as *mut u8) = 3 }); }
    println!("{n} {:?}", vec![a, &2]);
}
#[allow(static_mut_refs, enum_intrinsics_non_enums, undropped_manually_drops, let_underscore_lock)]
mod by_module {
    use super::*;
    pub fn f() {
        let same = |a: &u8, b: &u8| format!("{}", mem::discriminant(a) == mem::discriminant(b));
        println!("{} {:?}", same(&1, &1), vec![mem::discriminant(&1u8) == mem::discriminant(&2)]);
        show!(drop(ManuallyDrop::new(1)));
        own!({ let _ = LOCK.lock(); 2 });
        twice!(unsafe { LIST.iter().sum::<u32>() });
    }
}
fn main() {
    by_fn(&vec![1, 2]);
    by_statement(&1);
    by_module::f();
    println!("{:?} {}", vec![1, 2], format!("{}", 3));
    println!("{:?}", [1, 2, 3].iter().map(|x| x + 1).collect::<Vec<_>>());
}
