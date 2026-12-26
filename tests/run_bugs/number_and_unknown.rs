// What a number is compared with may be another type where an impl says so (`archived == value` in rkyv, whose test has
// a closure with the types of an associated type that is known later), and is a number of its own type elsewhere.
use std::fmt::Debug;
trait Archive {
    type Archived: Debug;
    fn archive(&self) -> Self::Archived;
}
#[derive(Debug, Clone, Copy)]
struct I32Le([u8; 4]);
#[derive(Debug, Clone, Copy)]
struct F32Le([u8; 4]);
#[derive(Debug)]
struct Archived3<A, B, C>(A, B, C);
macro_rules! archive {
    ($($from:ty, $to:ty, $new:expr;)*) => {
        $(impl Archive for $from {
            type Archived = $to;
            fn archive(&self) -> $to {
                $new(*self)
            }
        })*
    };
}
archive! {
    i32, I32Le, |x: i32| I32Le(x.to_le_bytes());
    f32, F32Le, |x: f32| F32Le(x.to_le_bytes());
    bool, bool, |x| x;
    u8, u8, |x| x;
}
impl<A: Archive, B: Archive, C: Archive> Archive for (A, B, C) {
    type Archived = Archived3<A::Archived, B::Archived, C::Archived>;
    fn archive(&self) -> Self::Archived {
        Archived3(self.0.archive(), self.1.archive(), self.2.archive())
    }
}
impl PartialEq<I32Le> for i32 {
    fn eq(&self, o: &I32Le) -> bool {
        *self == i32::from_le_bytes(o.0)
    }
}
impl PartialEq<F32Le> for f32 {
    fn eq(&self, o: &F32Le) -> bool {
        *self == f32::from_le_bytes(o.0)
    }
}
fn with<T: Debug + Archive>(value: &T, compare: impl Fn(&T, &T::Archived)) {
    compare(value, &value.archive())
}
fn main() {
    with(&(24, true, 16f32), |(a, b, c), Archived3(d, e, f)| {
        assert_eq!(a, d);
        assert_eq!(b, e);
        assert_eq!(c, f);
        println!("{} {} {} {}", a == d, *a != *d, *c == *f, 1.5f32 == *f);
    });
    // A number of its own type all the same.
    let mut all = Vec::new();
    let first = |l: &Vec<_>| 3 == l[0];
    all.push(3u8);
    println!("{} {}", first(&all), 7 == "7".parse().unwrap_or(all[0] as i32));
}
