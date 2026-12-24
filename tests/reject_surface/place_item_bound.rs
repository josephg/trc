trait T { type A: Copy; }
impl T for u8 {
    type A = String;
}
fn main() {}
