// A default may name the lifetimes and parameters before it.
pub type Two<'a, T, S = &'a T> = (&'a T, S);

fn other<'a, 'b>(x: Two<'a, u8>, y: Two<'b, u8>) -> &'a u8 {
    y.1 //~ ERROR
}

fn main() {}
