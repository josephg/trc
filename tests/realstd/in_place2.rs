fn same<A, B>(a: *const A, b: &Vec<B>, n: &str) { println!("{n} {} {} {}", a as usize == b.as_ptr() as usize, size_of::<B>(), b.capacity()); }
fn main() {
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map(|e| e as i64).collect::<Vec<_>>(), "i64");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map(|e| [e as u32;2]).collect::<Vec<_>>(), "[u32;2]");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map(|e| [e]).collect::<Vec<_>>(), "[e]");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map(|e| std::num::NonZero::new(e).unwrap()).collect::<Vec<_>>(), "nz");
  let v = vec![&1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map(|e| Some(e)).collect::<Vec<_>>(), "o&");
  let v = vec![1usize; 256]; let p = v.as_ptr(); same(p, &v.into_iter().map(|e| std::num::NonZero::new(e)).collect::<Vec<_>>(), "o nz");
}
