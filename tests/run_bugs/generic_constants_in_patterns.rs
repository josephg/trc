// Constants with the parameters of the fn around in their arguments, whose values do not depend on these.
struct Gen<T, const N: usize>([T; N]);
impl<T, const N: usize> Gen<T, N> {
    const MAX: u32 = 3;
    const LOW: u8 = b'a' + 1;
    fn few(x: u32) -> bool { matches!(x, 0..=Self::MAX) }
    fn sort(x: u8) -> u8 {
        match x {
            Self::LOW => 1,
            b'a'..=b'z' => 2,
            _ => 3,
        }
    }
}
trait Tag {
    const TAG: usize;
}
impl<T> Tag for T {
    const TAG: usize = 10;
}
fn tagged<T>(a: usize) -> bool { matches!(a, <T as Tag>::TAG) }

// Of a type without parameters, in a fn that has some.
trait Size {
    const SIZE: usize;
}
impl Size for u8 {
    const SIZE: usize = 1;
}
fn small<T>(_: T, a: usize) -> bool { matches!(a, <u8 as Size>::SIZE) }

fn main() {
    let _ = Gen([0u8; 2]).0;
    println!("{} {}", Gen::<u8, 2>::few(3), Gen::<u8, 2>::few(4));
    println!("{} {} {}", Gen::<u8, 2>::sort(b'b'), Gen::<u8, 2>::sort(b'c'), Gen::<u8, 2>::sort(b'!'));
    println!("{} {}", tagged::<String>(10), tagged::<u8>(1));
    println!("{} {}", small("", 1), small((), 2));
}
