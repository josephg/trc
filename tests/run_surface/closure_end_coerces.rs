// The end of a closure becomes the boxed object that was returned before.
use std::iter; type S<'a> = Box<dyn Iterator<Item = Result<u8, String>> + 'a>;
fn f<'a>(g: Vec<Result<Vec<u8>, String>>, k: &'a u8) -> S<'a> { Box::new(g.into_iter().flat_map(move |g| { let g = match g { Ok(g) => g, Err(e) => return Box::new(iter::once(Err(e))) as S<'a> };
  if g.is_empty() { return Box::new(iter::empty()); } Box::new(g.into_iter().map(move |x| Ok(x + *k))) })) }
fn main() { println!("{:?}", f(vec![Ok(vec![1, 2]), Err("e".into()), Ok(vec![])], &5).collect::<Vec<_>>()); }
