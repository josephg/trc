// What the panics of 128-bit arithmetic say.
use std::hint::black_box as bb;
use std::ops::Neg;
fn t<R>(f: fn() -> R) { if let Err(e) = std::panic::catch_unwind(f) { println!("{}", e.downcast_ref::<String>().map(|s| s.as_str()).or(e.downcast_ref::<&str>().copied()).unwrap()); } else { println!("fine"); } }
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    t(|| -bb(i128::MIN));
    t(|| bb(i128::MIN).neg());
    t(|| Some(bb(i128::MIN)).map_or(1, i128::neg));
    t(|| bb(i128::MIN) - 1);
    t(|| bb(0u128) - 1);
    t(|| bb(i128::MAX) + 1);
    t(|| bb(i128::MAX) * 2);
    t(|| bb(1i128) << bb(128u32));
    t(|| bb(1i128) >> bb(128u32));
    t(|| bb(1i128) << bb(1u128 << 64));
    t(|| bb(1i128) >> bb(1u128 << 64));
    t(|| bb(1i32) >> bb(1u128 << 64));
    t(|| -bb(5i128));
}
