fn b<'a>(v: &'a Vec<u8>) -> Box<dyn Fn() -> usize + 'a> { Box::new(move || v.len()) }
fn main() { let mut v = vec![1]; let f = b(&v);
 v.push(1);
 println!("{}", f()); }
