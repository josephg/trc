// The block holds the future of `twice<End>`, which holds that of the block: neither is seen to be endless before the type is known.
#![feature(impl_trait_in_assoc_type)]
use std::future::Future;
trait Step { type Next: Future<Output = ()>; fn step(self) -> Self::Next; }
async fn twice(t: impl Step) { t.step().await; }
struct End;
impl Step for End { type Next = impl Future<Output = ()>; fn step(self) -> Self::Next { async move { twice(self).await; } } }
fn main() { let _ = twice(End); }
