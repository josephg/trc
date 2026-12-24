struct S<'a, 'b = 'static>(&'a u8, &'b u8); //~ ERROR

fn main() {}
