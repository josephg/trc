fn it<'a>(v: &'a Vec<u8>) -> impl Iterator<Item = u8> + 'a { v.iter().copied() }
fn main() { let mut v = vec![1]; let mut i = it(&v);
 v.push(2);
 println!("{:?}", i.next()); }
