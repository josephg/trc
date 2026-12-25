struct Two<'a, 'b>(&'a u8, &'b u8);
impl<'a, 'b> Drop for Two<'a, 'b> where 'a: 'b { //~ ERROR
    fn drop(&mut self) {}
}

fn main() {}
