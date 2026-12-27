// `|a, b| a - b`: that `a` is a number says nothing of `b`, which may be a reference to one. So its type waits until a
// call tells it.
fn main() {
    let minus = |a, b| (a - b) << 1;
    println!("{}", minus(9u8, &2));
    let given = |a: u32, b| {
        let c: u32 = a * b;
        c + 1
    };
    println!("{}", given(3, &4));
    let twice = |x| 1.5 * x;
    println!("{}", twice(&2.0));
    let shift = |a: u32, b| a << b;
    println!("{}", shift(3, &4u8));

    // All that needs no reference stays as it is.
    let add = |a, b| a + b;
    println!("{} {}", add(1, 2), [1, 2].iter().fold(0, |a, b| a + b));
    let index = |a: usize, b| [1, 2, 3][a + b];
    println!("{}", index(1, 1));
    let curried = |a| move |b| 10 * a + b;
    println!("{}", curried(4)(3));
    let wide = |a: u128, b| a + b;
    println!("{}", wide(u64::MAX as u128, 1));
    let mut sum = 0u32;
    let mut count = |x| sum = sum + x;
    count(3);
    count(4);
    println!("{sum}");
}
