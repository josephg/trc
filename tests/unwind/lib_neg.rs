// `neg` of a number checks for overflow as the program does, also where a fn of the library without checks calls it.
use std::num::{NonZero, Wrapping};
use std::panic::catch_unwind;
use std::hint::black_box;
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let t = |f: fn()| if catch_unwind(f).is_ok() { "fine" } else { "panic" };
    println!("{}", t(|| { black_box(-NonZero::new(black_box(i8::MIN)).unwrap()); }));
    println!("{}", t(|| { black_box(-NonZero::new(black_box(i64::MIN)).unwrap()); }));
    println!("{}", t(|| { black_box(-NonZero::new(black_box(7i8)).unwrap()); }));
    println!("{} {}", -Wrapping(black_box(i8::MIN)), black_box(i32::MIN).wrapping_neg());
    println!("{}", t(|| { black_box([i32::MAX, black_box(1)].iter().sum::<i32>()); }));
    println!("{}", t(|| { black_box([i32::MIN, black_box(-1)].iter().product::<i32>()); }));
    println!("{}", t(|| { black_box(black_box(i16::MIN).abs()); }));
}
