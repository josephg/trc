use std::num::NonZero;
fn same<A, B>(a: *const A, b: &Vec<B>, n: &str) { println!("{n} {}", a as usize == b.as_ptr() as usize); }
fn main() {
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map(|x| x + 1).collect::<Vec<usize>>(), "map");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().enumerate().map(|x| x.0).collect::<Vec<usize>>(), "enum");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().zip(std::iter::repeat(1)).map(|x| x.0).collect::<Vec<usize>>(), "zip");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map_while(Some).collect::<Vec<usize>>(), "mapwhile");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().skip(1).collect::<Vec<usize>>(), "skip");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map(|e| if e != 9 { Ok(NonZero::new(e)) } else { Err(()) }).collect::<Result<Vec<_>, _>>().unwrap(), "result");
  let v = vec![1usize; 256]; let r: Vec<&usize> = v.iter().collect(); let p = r.as_ptr(); same(p, &r.into_iter().copied().collect::<Vec<usize>>(), "copied");
  let r: Vec<&usize> = v.iter().collect(); let p = r.as_ptr(); same(p, &r.into_iter().cloned().collect::<Vec<usize>>(), "cloned");
}
