trait Lend {
    type Item<'a>;
}
impl<'s> Lend for &'s u8 {
    type Item<'b> = u8 where 'b: 's; //~ ERROR
}

fn main() {}
