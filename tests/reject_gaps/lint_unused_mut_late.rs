#![deny(unused_mut)]
fn main() {
    let mut late; //~ ERROR
    late = 1;
    println!("{late}");
    let mut twice;
    twice = 1;
    println!("{twice}");
    twice = 2;
    println!("{twice}");
    let mut through = &mut 0; //~ ERROR
    let _ = move || { *through = 1; };
    let mut boxed = Box::new(1);
    *boxed = 2;
    println!("{boxed}");
}
