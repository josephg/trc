// What a closure captures of a reference to a type that may have no size is what that points to: the variable may change or end.
trait Show { fn show(&self) -> String; }
impl Show for [u8] { fn show(&self) -> String { format!("{self:?}") } }
impl Show for u8 { fn show(&self) -> String { format!("{self}") } }

fn counts<'a, S: ?Sized + AsRef<str>>(s: &'a S) -> impl Iterator<Item = usize> + 'a { (0..2).map(move |i| s.as_ref().len() + i) }
fn lent<S: ?Sized + AsRef<str>>(s: &S) -> impl Iterator<Item = usize> + '_ { (0..2).map(|i| s.as_ref().len() + i) }
fn shown<'a, T: ?Sized + Show>(mut s: &'a T, other: &'a T) -> (String, String) {
    let first = || s.show();
    let by_ref = || (&*s).show();
    s = other;
    let then = first() + &by_ref();
    (then, s.show())
}
fn boxed<'a, T: ?Sized + Show>(s: &'a T) -> Box<dyn Fn() -> String + 'a> { Box::new(|| T::show(s)) }
trait Bump { fn bump(&mut self) -> u32; }
impl Bump for [u32] { fn bump(&mut self) -> u32 { self[0] += 1; self[0] } }
fn bumped<T: ?Sized + Bump>(s: &mut T) -> u32 {
    let mut c = || s.bump();
    c() + c() + s.bump()
}
fn main() {
    println!("{:?} {:?}", counts("abc").collect::<Vec<_>>(), lent("abcd").collect::<Vec<_>>());
    println!("{:?}", shown::<[u8]>(&[1, 2], &[3]));
    println!("{:?}", shown::<dyn Show>(&1, &2));
    println!("{}", boxed::<[u8]>(&[7])());
    println!("{}", bumped::<[u32]>(&mut [1, 2]));
}
