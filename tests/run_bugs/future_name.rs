// The future of an `async` closure has a name.
use std::any::type_name_of_val;
fn main() {
    let s = String::from("x");
    let a = async |n: usize| n + s.len();
    let b = async move |n: u8| n;
    let inner = |n: &str| n.ends_with("main::{{closure}}::{{closure}}");
    println!("{} {}", inner(type_name_of_val(&a(1))), inner(type_name_of_val(&b(1))));
}
