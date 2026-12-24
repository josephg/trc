struct M<'a> {
    a: &'a [u8],
    b: [u8; Self::N], //~ ERROR
}

impl<'a> M<'a> {
    const N: usize = 4;
}

fn main() {}
