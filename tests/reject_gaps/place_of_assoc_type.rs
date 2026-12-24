// The type in the impl is blamed, not the head of the impl.
trait Shape {
    type Size: Copy;
}
struct Big;

impl Shape for u8 {
    type Size = Big; //~ ERROR
}

fn main() {}
