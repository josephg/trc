mod T { pub struct U; }
fn f<T>() {
    use T::U; //~ ERROR
}
fn main() { f::<u8>(); }
