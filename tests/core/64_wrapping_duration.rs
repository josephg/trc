// `Wrapping`, `Saturating` and `Duration` of the real core.
use std::{mem::size_of, num::{Saturating, Wrapping}, time::Duration};
const D: Duration = Duration::from_millis(2_569); static S: Saturating<u8> = Saturating(250);
fn main() {
    let (mut a, b) = (Wrapping(250u8), Wrapping(10u8));
    println!("{} {} {} {:?} {:x} {:?}", a + b, b - a, a * b, a / b, a % b, -b);
    a += b; a -= 3; a *= &b; a <<= 9; a ^= Wrapping(0x55); a |= 1; a &= !b; println!("{a} {:?} {}", a >> 1usize, a > b);
    println!("{:?} {:?}", Wrapping(i64::MIN) / Wrapping(-1), !Wrapping(3i128));
    println!("{} {}", Saturating(0x1234u16).swap_bytes().pow(2), [Wrapping(200u8), Wrapping(100)].iter().fold(Wrapping(0), |x, y| x + *y));
    let mut s = S; s += 10; println!("{s} {} {} {}", s - Saturating(1), Saturating(-100i8) - Saturating(100), Saturating(i32::MIN) / Saturating(-1));
    println!("{:?} {:?} {:?} {:?}", D, D * 3, D / 7, Duration::MAX);
    println!("{:.2?} {:>12?} {:<9.0?}| {:+?}", D, Duration::from_micros(1500), Duration::from_nanos(999), Duration::ZERO);
    println!("{} {} {} {}", D.as_secs(), D.subsec_millis(), D.as_nanos(), D.as_secs_f64());
    println!("{:?} {:?} {:?}", D.checked_sub(Duration::from_secs(3)), D.checked_add(Duration::MAX), D.saturating_sub(Duration::from_secs(9)));
    println!("{:?} {:?} {:?}", Duration::from_secs_f64(2.7), Duration::try_from_secs_f32(-1.0), Duration::try_from_secs_f64(1e40).is_err());
    println!("{:?} {:?}", Duration::from_secs(5).mul_f32(0.3), Duration::from_secs_f32(1.5).div_f64(3.14));
    let l = [Duration::new(1, 999_999_999), Duration::new(3, 2)]; println!("{:?} {:?} {:?}", l.iter().sum::<Duration>(), l[0].max(l[1]), l[0].abs_diff(l[1]));
    println!("{} {} {} {}", size_of::<Duration>(), size_of::<Option<Duration>>(), size_of::<Option<Option<Duration>>>(), size_of::<Wrapping<u16>>());
    println!("{:?} {}", Some(D).map(|d| d + d), None::<Duration>.is_none() && Duration::default().is_zero());
}
