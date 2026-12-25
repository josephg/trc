// What a call is expected to give is not taken for what the next one gives.
fn twice<T>(f: impl Fn(T) -> T) -> impl Fn(T) -> T { move |x| f(f(x)) }
fn pick<T>(t: T, _: impl Fn(T) -> T) -> T { t }
fn main() {
    let a: u16 = 3u16.wrapping_add(u16::try_from(twice(|v| v)(22u64)).unwrap_or(5));
    let b: u8 = 9u8.wrapping_sub({ let f = |v| v; f(2u64) as u8 });
    assert_eq!((a, b), (25, 7));
    // An open argument has the type expected of the result before a closure uses it.
    let f = |v| { let x: i64 = pick(v, |a| a.wrapping_mul(2)); x };
    let g = |v| 5i64.max(Some(v).map_or(v, |a| a.wrapping_mul(3)));
    assert_eq!((f(3), g(4)), (3, 12));
}
