// Operations that would always panic, but are never reached or are allowed: no error.
const N: usize = 0;
const ALL: [u8; 3] = [1, 2, 3];

struct Width<const K: usize>;
impl<const K: usize> Width<K> {
    fn tenth() -> usize { if K == 0 { 0 } else { 10 / K } }
    fn last(a: &[u8; K]) -> u8 { if K > 0 { a[K - 1] } else { 0 } }
}

#[allow(unconditional_panic)]
fn allowed(run: bool) -> u8 { if run { [1u8, 2][7] } else { 4 } }

#[allow(arithmetic_overflow)]
fn wraps(run: bool) -> u8 { if run { 255u8 + 1 } else { 5 } }

fn main() {
    if N != 0 { println!("{}", 5 / N); }
    let both = N > 0 && 5 / N > 1;
    let either = N == 0 || 5 / N > 1;
    let fifth = if N > 5 { ALL[N + 5] } else { 0 };
    println!("{both} {either} {fifth} {} {}", Width::<0>::tenth(), Width::<5>::tenth());
    println!("{} {}", Width::<3>::last(&ALL), Width::<0>::last(&[]));
    match N { 0 => println!("none"), n => println!("{}", 5 / n) }
    while N > 0 { println!("{}", 7 / N); }
    println!("{} {}", allowed(false), wraps(false));
    println!("{:?} {}", 255u8.checked_add(1), 255u8.wrapping_add(1));
    println!("{} {}", i32::MAX - 1 + 1, -128i8);
}
