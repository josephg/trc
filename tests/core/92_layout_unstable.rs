// Methods of `Layout` that are not stable do not hide those of traits.
use std::alloc::Layout; trait Up { fn pad(&self, a: usize) -> usize; fn repeat(&self, n: usize) -> usize; }
impl Up for Layout { fn pad(&self, a: usize) -> usize { self.size() % a } fn repeat(&self, n: usize) -> usize { self.pad(self.align()) + n } }
trait Up2 { fn alignment(&self) -> i32; fn padding_needed_for(&self, a: usize) -> usize; fn r(&self) -> Option<usize>; } 
impl Up2 for Layout { fn alignment(&self) -> i32 { 3 } fn padding_needed_for(&self, a: usize) -> usize { a - 1 } fn r(&self) -> Option<usize> { self.size().checked_add(self.padding_needed_for(self.align())) } }
fn main() { let l = Layout::from_size_align(8, 4).unwrap(); println!("{:?} {}", Up2::r(&l), Up2::alignment(&l)); }
