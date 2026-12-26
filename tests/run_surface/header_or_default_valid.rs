pub struct It<'a, T> { a: std::slice::IterMut<'a, T>, n: usize }
fn a<'a, T>(_v: &'a mut u8) -> It<'a, T> { It { a: [].iter_mut(), n: 0 } }
fn b<'a, T>() -> std::slice::Iter<'a, T> { [].iter() }
fn c<'a>(n: u8) -> std::slice::Iter<'a, u8> { [n; 0].iter() }
fn d<'a>() -> std::slice::Iter<'a, u8> { [1, 2].iter() }
fn f<'a>() -> std::slice::Chunks<'a, u8> { (&[1, 2]).chunks(1) }
fn g<'a, T>() -> std::slice::ChunksMut<'a, T> { [].chunks_mut(1) }
fn h<'a, T>() -> Option<&'a T> { [].first() }
fn i<'a, T>() -> &'a mut [T] { [].as_mut_slice() }
fn main() {}
