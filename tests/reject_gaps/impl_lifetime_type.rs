trait Keep {
    fn keep<'x, T>(_: &'x u8, _: T);
}
impl Keep for u8 {
    fn keep<'x, T: 'x>(_: &'x u8, _: T) {} //~ ERROR
}

fn main() {}
