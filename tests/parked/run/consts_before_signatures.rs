// Constants in types of signatures, headers and fields call fns whose own signatures have such constants in turn, in
// any order in the text. Each is read when the first one asks for it.
use std::ops::Add;

// In the signature of a fn before the one it needs, which needs a third.
fn first(x: [u8; second([0; third(2)])]) -> usize {
    x.len()
}
const fn second(x: [u16; third(2)]) -> usize {
    x.len() + third(x.len())
}
const fn third(n: usize) -> usize {
    n + ONE
}
const ONE: usize = [0u8; one()].len();
const fn one() -> usize {
    1
}

// In the header of an impl, for the type and for an argument of the trait, with fns of an impl behind it.
trait Has<T> {
    const N: usize;
    fn has(&self, x: T) -> usize;
}
impl Has<[u8; third(5)]> for [u32; third(6)] {
    const N: usize = Sizes::of([0u8; second([0; 3])].len());
    fn has(&self, x: [u8; Sizes::of(3)]) -> usize {
        x.len() * 100 + self.len() + <Self as Has<[u8; 6]>>::N * 10_000
    }
}
struct Sizes;
impl Sizes {
    const BASE: usize = third(3);
    const fn of(n: usize) -> usize {
        n + Self::extra([1; Self::BASE])
    }
    const fn extra(x: [usize; Self::BASE]) -> usize {
        x[0] + x.len() / 2
    }
}

// In fields, of a struct whose method is asked for, and in the bounds of a trait and of a struct.
struct Table {
    rows: [Row; Table::rows(&Table::KIND)],
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Row([u8; size_of_row()]);
const fn size_of_row() -> usize {
    std::mem::size_of::<[u16; Table::rows(&Kind::Small)]>()
}
#[derive(Clone, Copy)]
enum Kind {
    Small,
    Large = 1 + third(3) as isize,
}
impl Table {
    const KIND: Kind = Kind::Large;
    const fn rows(kind: &Kind) -> usize {
        match *kind {
            Kind::Small => 2,
            Kind::Large => Kind::Large as usize,
        }
    }
}
trait Wide: Has<[u8; third(5)]> + Sized
where
    [u8; second([0; 3])]: Default,
{
    type Item: Has<[u8; third(5)]>;
    fn wide(&self, x: [Self::Item; third(0)]) -> usize {
        self.has([0; 6]) + x[0].has([0; third(5)])
    }
}
impl Wide for [u32; 7] {
    type Item = [u32; third(6)];
}
struct Bound<T: Has<[u8; third(5)]>>(T);
impl<T: Has<[u8; third(5)]>> Bound<T> {
    fn ask(&self) -> usize {
        self.0.has([9; third(5)])
    }
    const LEN: usize = third(5);
}

// Behind an alias, in a result, with a constructor as a value, and as the default of a constant parameter.
type Line = [i64; line(Some)];
const fn line(f: fn(usize) -> Option<usize>) -> usize {
    let _ = f;
    match (Pair as fn(usize, [u8; third(1)]) -> Pair, Pair(4, [0; 2])) {
        (_, Pair(n, x)) => n - x.len() + 1,
    }
}
struct Pair(usize, [u8; third(1)]);
fn result() -> Line {
    [5; third(2)]
}
struct Filled<const N: usize = { second([0; 3]) }>([u8; N]);
impl Default for Filled {
    fn default() -> Self {
        Filled([1; 7])
    }
}
impl Add<[u8; third(ONE)]> for Filled {
    type Output = [u8; second([0; third(2)])];
    fn add(self, x: [u8; 2]) -> [u8; 7] {
        let mut l = self.0;
        l[6] = x[1];
        l
    }
}

// In the types of statics and constants, and in the signatures of generic and nested fns.
static NAMES: [&str; Table::rows(&Kind::Small)] = ["a", "b"];
fn generic<T: Copy, const N: usize>(x: [T; N], y: [T; third(1)]) -> ([T; N], T) {
    fn inner(x: [u8; inner_len()]) -> usize {
        const fn inner_len() -> usize {
            1
        }
        x.len() + inner_len()
    }
    const fn inner_len() -> usize {
        third([0; ONE].len() + ONE + { [(); 0].len() })
    }
    assert_eq!(inner([0; 3]), 4);
    (x, y[0])
}

fn main() {
    println!("{}", first([0; 7]));
    println!("{}", [0u32; 7].has([0; 6]));
    println!("{}", [0u32; 7].wide([[1; 7]; 1]));
    let t = Table { rows: [Row([3; 4]); 5] };
    println!("{:?} {}", t.rows[4], t.rows.len());
    println!("{} {}", Bound([0u32; 7]).ask(), Bound::<[u32; 7]>::LEN);
    println!("{:?}", result());
    println!("{:?}", Filled::default() + [2, 3]);
    println!("{NAMES:?} {:?}", generic([1, 2, 3], [4, 5]));
}
