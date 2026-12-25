// Where a `&dyn Ar` is expected a type that is not known yet may be taken for the object. What comes later may say otherwise.
trait Ar { fn n(&self) -> usize; }
struct P<T>(Vec<T>);
impl<T> Ar for P<T> { fn n(&self) -> usize { self.0.len() } }
impl From<Vec<u32>> for P<u32> { fn from(v: Vec<u32>) -> Self { P(v) } }
impl Ar for u32 { fn n(&self) -> usize { *self as usize } }
fn take(a: &dyn Ar) -> Result<usize, u8> { Ok(a.n()) }
fn get(a: &P<u32>) -> Result<usize, u8> { Ok(a.0.len()) }
fn sum() -> Result<usize, u8> {
    let mut b = vec![];
    for i in 0..3 { b.extend_from_slice(&[i, 2]); }
    let b = b.into();
    let v = take(&b)?;
    let w = get(&b)?;
    Ok(v + w)
}
fn take_mut(a: &mut dyn Ar) -> usize { a.n() }
fn set(a: &mut u32) { *a = 7; }
fn main() {
    println!("{:?}", sum());
    let mut b = 4u8.into();
    let v = take_mut(&mut b);
    set(&mut b);
    let w = take_mut(&mut b);
    let mut c = Default::default();
    take_mut(&mut c);
    let d: u32 = c;
    println!("{v} {w} {d}");
}
