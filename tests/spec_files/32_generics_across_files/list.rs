pub struct List<T> { v: T, pub n: usize }
impl<T: Copy> List<T> { pub fn new(v: T) -> Self { List { v, n: 1 } } pub fn get(&self) -> T { self.v } pub fn set(&mut self, v: T) { self.v = v; self.n += 1; } }
