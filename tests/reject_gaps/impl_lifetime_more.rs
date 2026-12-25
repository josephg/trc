trait Show {
    fn show<'x, 'y>(&'x self) -> Box<dyn Fn() + 'y> where 'x: 'y;
}
impl Show for u8 {
    fn show<'x, 'y>(&'x self) -> Box<dyn Fn() + 'y> where 'x: 'y, 'y: 'x { todo!() } //~ ERROR
}

fn main() {}
