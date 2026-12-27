// A lifetime can only outlive others.
struct Held<'a: Copy>(&'a u8); //~ ERROR expected one of `,`, `>`, or lifetime, found `Copy`

fn main() {}
