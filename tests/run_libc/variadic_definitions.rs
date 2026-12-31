// Fns with `...` that the program itself defines: arguments in registers and on the stack.
use std::ffi::{c_int, VaList};
unsafe extern "C" fn sum(n: c_int, mut args: ...) -> f64 {
    let mut all = 0.0;
    for i in 0..n {
        all = all * 2.0 + if i % 2 == 0 { unsafe { args.next_arg::<f64>() } } else { unsafe { args.next_arg::<i64>() as f64 } };
    }
    all
}
unsafe extern "C" fn first_two(mut args: ...) -> (i32, i32) {
    let again = args.clone();
    unsafe { (args.next_arg(), second(again)) }
}
unsafe fn second(mut args: VaList<'_>) -> i32 {
    unsafe {
        args.next_arg::<i32>();
        args.next_arg()
    }
}
struct S(i32);
impl S {
    unsafe extern "C" fn plus(&self, by: i32, mut args: ...) -> i32 {
        (self.0 + unsafe { args.next_arg::<i32>() }) * by
    }
}
fn main() {
    unsafe {
        println!("{}", sum(3, 1.5f64, 2i64, 0.5f64));
        println!("{}", sum(19, 1.0, 1i64, 1.0, 2i64, 1.0, 3i64, 1.0, 4i64, 1.0, 5i64, 1.0, 6i64, 1.0, 7i64, 1.0, 8i64, 1.0, 9i64, 1.0));
        println!("{:?} {}", first_two(7, 8), S(2).plus(10, 3));
        let f: unsafe extern "C" fn(c_int, ...) -> f64 = sum;
        println!("{}", f(1, 4.25f64));
    }
}
