// The lifetimes in an alias are known also where parameters with defaults are left out.
pub struct Mut<'a, T, R = usize>(&'a mut [T], R);
pub struct Mat<I>(pub I);
pub type MatMut<'a, T, R = usize> = Mat<Mut<'a, T, R>>;

fn other<'a, 'b>(x: MatMut<'a, u8>, y: MatMut<'b, u8>) -> MatMut<'a, u8> {
    y //~ ERROR
}

fn main() {}
