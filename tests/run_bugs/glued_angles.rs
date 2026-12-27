// The `>` that ends a list of parameters or arguments, glued to what comes behind it.
type Shared<'a>=&'a u8;
type Of<T>=Vec<T>;
type Array<const N: usize>=[u8; N];
type Items<T> where T: Iterator<Item = u8> = Vec<T>;
type Bounded<T> where T: Into<Option<u8>>=Vec<T>;

struct Default1<T = Vec<Vec<u8>>>(T);
const NESTED: Option<Option<u8>>=Some(None);
static ONE: Option<u8>=Some(1);

trait Lend {
    type Item<'a>
    where
        Self: 'a;
    type Many<T>;
    fn lend(&self) -> Self::Item<'_>;
}
impl Lend for u8 {
    type Item<'a>=&'a u8;
    type Many<T>=Vec<Vec<T>>;
    fn lend(&self) -> &u8 {
        self
    }
}
fn takes<T>(t: T) -> u8
where
    T: for<'a> Lend<Item<'a>=&'a u8, Many<u8>=Vec<Vec<u8>>>,
{
    *t.lend()
}

macro_rules! same {
    ($($t:tt)*) => { $($t)* };
}
macro_rules! typed {
    ($name:ident: $t:ty=$e:expr) => { let $name: $t=$e; };
}
same! {
    type Inner<'a>=&'a u8;
    struct Holds;
    impl Lend for Holds {
        type Item<'a>=u16;
        type Many<T>=T;
        fn lend(&self) -> u16 { 7 }
    }
}

fn main() {
    let (a, b): (Shared, Inner) = (&1, &2);
    let c: Of<u8>=vec![*a, *b];
    let d: Array<2>=[3, 4];
    let e: Option<Vec<Vec<u8>>>=Some(vec![c]);
    let f: Option<Items<std::vec::IntoIter<u8>>>=None;
    let g: Option<Bounded<u8>>=None;
    println!("{e:?} {d:?} {} {}", f.is_none(), g.is_none());
    println!("{:?} {NESTED:?} {ONE:?} {} {}", Default1::<Vec<Vec<u8>>>(vec![]).0, takes(9u8), Holds.lend());
    typed!(h: Vec<Vec<u8>>=vec![vec![5]]);
    println!("{h:?}");

    let mut n = 64u32;
    n>>=1;
    println!("{} {}", n as u32>>1>>1, n>=1);
}
