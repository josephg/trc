// A closure with a return type has a block as its body: what follows that belongs to the closure.
// Types that are too big are no mistake as long as nothing has them.
#![allow(dead_code)]
struct Unused([u8; 1 << (usize::BITS - 3)]);

fn twice(x: Option<u32>) -> Result<u32, String> {
    let Some(x) = x else { return Err("none".into()) };
    Ok(2 * x)
}

fn main() {
    let five: u8 = || -> u8 { 5 }();
    let second = || -> [u8; 2] { [five, five + 1] }()[1];
    let length = move || -> String { "ab".repeat(second as usize) }().len();
    let sum = |a: u8, (b, _): (u8, u8)| -> u8 { a + b + five }(1, (2, 3)) + 1;
    let add = |a: u8| -> u8 { a + five };
    let taken = five > 4 && || -> bool { second == 6 }();
    let (text, n) = |x: &str| -> (String, usize) { (x.to_uppercase(), x.len()) }("abc");
    println!("{}", std::mem::size_of_val(&async move |x: u8| -> u8 { x + five }(1)) > 0);
    println!("{five} {second} {length} {sum} {} {taken} {text} {n}", add(1));
    println!("{:?} {:?}", twice(Some(4)), twice(None));
}
