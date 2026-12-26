// An argument that is lent on begins its change with the call, but not one that becomes another type on the way: by a call of
// `deref_mut`, or as an array becomes a slice. What is in a box is there without a call.
use std::ops::{Deref, DerefMut};
struct Own(Vec<u32>);
impl Deref for Own {
    type Target = Vec<u32>;
    fn deref(&self) -> &Vec<u32> {
        &self.0
    }
}
impl DerefMut for Own {
    fn deref_mut(&mut self) -> &mut Vec<u32> {
        &mut self.0
    }
}
trait Any {}
impl Any for Own {}
fn slice(_: &mut [u32], _: usize) {}
fn vec(_: &mut Vec<u32>, _: usize) {}
fn object(_: &mut dyn Any, _: usize) {}
fn by_deref(v: &mut Vec<u32>, o: &mut Own) {
    slice(v, v.len()); //~ ERROR
    vec(o, o.0.len()); //~ ERROR
}
fn by_size(a: &mut [u32; 4], o: &mut Own) {
    slice(a, a.len()); //~ ERROR
    object(o, o.0.len()); //~ ERROR
}
fn generic<T: DerefMut<Target = Vec<u32>>>(v: &mut T) {
    vec(v, v.len()); //~ ERROR
}
fn fine(v: &mut Vec<u32>, b: &mut Box<[u32]>, c: &mut Box<Vec<u32>>, w: &mut Vec<u32>) {
    vec(v, v.len());
    slice(b, b.len());
    vec(c, c.len());
    slice(v, w.len());
}
fn main() {}
