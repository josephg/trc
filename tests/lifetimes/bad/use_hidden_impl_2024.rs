// edition 2024: all lifetimes in scope are captured
fn len(v: &Vec<u8>) -> impl Fn() -> usize { let n = v.len(); move || n }
fn main() { let mut v = vec![1]; let f = len(&v);
 v.push(2);
 println!("{}", f()); }
