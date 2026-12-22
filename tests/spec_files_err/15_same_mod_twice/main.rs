// E0428: two `mod x;` in one module
mod x;
mod y;
mod x; //~
fn main() {}
