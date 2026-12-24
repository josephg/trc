// Cut down from arrow-buffer: `rhs` is compared with a number of its own type before the result of `match` is known to have it.
// The variable with that type was made in a trial first, and then once more: the body was read again without end.
use std::{fmt::Debug, ops::Sub};
trait Native: Copy + Debug + PartialOrd + 'static { fn usize_as(i: usize) -> Self; }
impl Native for i64 { fn usize_as(i: usize) -> i64 { i as i64 } }
impl Native for i32 { fn usize_as(i: usize) -> i32 { i as i32 } }
struct Buffer(Vec<u8>, bool);
impl Buffer { fn into_vec<T: Native>(self) -> Result<Vec<T>, Self> { if self.1 { Err(self) } else { Ok(self.0.iter().map(|x| T::usize_as(*x as usize)).collect()) } } }
struct Scalar<T: Native>(Vec<T>);
impl<T: Native> From<Buffer> for Scalar<T> { fn from(b: Buffer) -> Self { Scalar(b.0.iter().map(|x| T::usize_as(*x as usize)).collect()) } }
impl<T: Native> std::ops::Deref for Scalar<T> { type Target = [T]; fn deref(&self) -> &[T] { &self.0 } }
fn subtract<O: Native + Sub<Output = O>>(b: Buffer, rhs: O) -> Vec<O> {
    let shifted: Vec<O> = match b.into_vec() {
        Ok(mut v) => {
            for offset in &mut v { *offset = *offset - rhs; }
            v
        }
        Err(buffer) => {
            let offsets = Scalar::<O>::from(buffer);
            offsets.iter().map(|offset| *offset - rhs).collect()
        }
    };
    shifted
}
fn main() {
    println!("{:?} {:?}", subtract(Buffer(vec![5, 6, 9], false), 5i64), subtract(Buffer(vec![5, 6, 9], true), 4i32));
}
