// Closures keep their checks for overflow where they become part of a fn of the library, which has none.
use std::{hint::black_box as bb, num::NonZero, panic::catch_unwind};
fn show<T: std::fmt::Debug>(f: impl FnOnce() -> T + std::panic::UnwindSafe) { println!("{:?}", catch_unwind(f).ok()); }
#[inline(always)] fn neg(x: i32) -> i32 { if x < 0 { -x } else { x } }
fn main() {
    // Nothing unwinds there.
    if cfg!(target_family = "wasm") { return; }
    show(|| bb(i32::MIN).abs());
    show(|| neg(bb(i32::MIN)));
    show(|| { let x = bb(i64::MIN); if x < 0 { -x } else { x } });
    show(|| NonZero::new(bb(i32::MIN)).map(|a| a.abs()));
    show(|| Some(bb(i32::MIN)).map(neg));
    show(|| [bb(i16::MIN), 3].iter().map(|a| a.abs()).max());
    show(|| [bb(i8::MIN), 3].iter().map(|a| if *a < 0 { -*a } else { *a }).fold(0i64, |x, y| x + y as i64));
    show(|| Some(bb(i64::MAX)).map(|a| if a > 5 { a + 1 } else { 7 }));
    show(|| Some(bb(0u32)).map(|a| if a < 5 { a - 1 } else { a }));
    show(|| Some(bb(200u8)).map(|a| { let mut n = 1; if a > 5 { n = a * 2; } n }));
    // The library's own arithmetic beside it wraps, and nothing is wrong with these.
    show(|| Some(bb(200u8)).map(|a| if a > 5 { a.wrapping_mul(3) } else { a.wrapping_neg() }));
    show(|| Some(bb(-5i32)).map(|a| if a < 0 { -a } else { a + 1 }));
}
