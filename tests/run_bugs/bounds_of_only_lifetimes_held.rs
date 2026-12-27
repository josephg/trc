// Types with bounds on nothing but lifetimes, used where these hold: by an impl, by a bound in scope, for all lifetimes.
// And closures of the right size for `transmute`.
use std::mem::transmute;

trait Tr {
    fn number(&self) -> u32;
}
impl Tr for &u8 {
    fn number(&self) -> u32 {
        **self as u32
    }
}
struct Rec<'a>(&'a u8)
where
    &'a u8: Tr;
impl Rec<'_> {
    fn get(&self) -> u32 {
        self.0.number()
    }
}
struct Field<'a>(Rec<'a>);
#[derive(Clone, Debug)]
enum Tree<'a>
where
    &'a u8: Tr,
{
    Leaf(&'a u8),
    Node(Box<Tree<'a>>),
}

// Only the bound in scope says it.
struct Vain<'a>(&'a str)
where
    &'a str: Tr;
fn moved<'a>(x: Vain<'a>) -> Vain<'a>
where
    &'a str: Tr,
{
    let y: Vain<'a> = x;
    let Vain(z) = y;
    Vain(z)
}

struct All<'a>(&'a u8)
where
    for<'b> &'b u8: Copy;
struct Iter<'a>
where
    std::slice::Iter<'a, u8>: Iterator<Item = &'a u8>,
{
    inner: std::slice::Iter<'a, u8>,
}
impl<'a> Iterator for Iter<'a> {
    type Item = &'a u8;
    fn next(&mut self) -> Option<&'a u8> {
        self.inner.next()
    }
}
type Short<'a> where &'a u8: Tr = Rec<'a>;

fn generic<T: Copy>(t: &T) -> bool {
    let f = move || *t;
    unsafe { transmute::<_, usize>(f) != 0 }
}

fn main() {
    let made: Option<Rec> = Some(Rec(&2));
    let short: Short = Rec(&5);
    println!("{} {} {}", made.unwrap().get(), Field(Rec(&3)).0.get(), short.get());
    println!("{:?}", Tree::Node(Box::new(Tree::Leaf(&1))).clone());
    println!("{} {}", All(&4).0, Iter { inner: [1u8, 2].iter() }.count());

    let k = 5u8;
    let by_value = move || k;
    let r = &k;
    let by_reference = move || *r;
    let nothing: [u8; 0] = unsafe { transmute(|| 1) };
    println!("{} {}", unsafe { transmute::<_, u8>(by_value) }, unsafe { transmute::<_, usize>(by_reference) != 0 });
    println!("{} {}", nothing.len(), generic(&k));
}
