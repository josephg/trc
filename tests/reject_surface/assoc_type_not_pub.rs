struct Own;
pub trait T { type A; }
pub struct P;
impl T for P {
    type A = Own; //~ ERROR private type `Own` in public interface
}
fn main() {}
