struct S<'b, T + 'b>(&'b T); //~ ERROR
fn main() {}
