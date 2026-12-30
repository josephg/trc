// `Item = Self::Of` in one result, and another fn after it: what the first gives is told without asking the impl.
trait Show { fn show(&self) -> i64; } impl Show for i32 { fn show(&self) -> i64 { *self as i64 } }
trait Src { type Item; fn next(&mut self) -> Option<Self::Item>; }
struct One(i32); impl Src for One { type Item = i32; fn next(&mut self) -> Option<i32> { Some(self.0) } }
struct R(i32);
trait Coll { type Of; fn iter(&self) -> impl Src<Item = Self::Of>; fn shown(&self) -> impl Src<Item = impl Show>; }
impl Coll for R { type Of = i32; fn iter(&self) -> impl Src<Item = i32> { One(self.0) } fn shown(&self) -> impl Src<Item = impl Show> { self.iter() } }
fn main() { println!("{}", R(1).shown().next().unwrap().show()); }
