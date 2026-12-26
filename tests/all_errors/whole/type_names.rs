// How types without a name of their own are called, and what is marked of the values that have them.
use std::cell::RefCell;
async fn future() {}
fn numbers() -> impl Iterator<Item = u8> + Clone {
    vec![1u8].into_iter()
}
struct Iter;
mod a {
    pub struct Iter;
}
fn main() {
    let _: () = numbers();
    let _: () = |a: u8| a;
    let _: () = [1u8].iter();
    let _: () = std::fmt::Error;
    let _: () = "a".chars();
    let _: () = Iter;
    let _: () = a::Iter;
    let _: () = std::fs::File::open("a");
    let _: () = Box::new(1u8) as Box<dyn std::fmt::Debug + Send>;
    let _: () = async { 1 };
    let _: () = std::sync::Mutex::new(1u8).lock();
    let _: () = RefCell::<Vec<u8>>::new(vec![]);
}
