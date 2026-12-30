use std::sync::Arc; trait VT { type Value; fn cur(&self) -> Self::Value; } type BVT<T> = Box<dyn VT<Value = T>>;
impl<T: VT + ?Sized> VT for Box<T> { type Value = T::Value; fn cur(&self) -> T::Value { (**self).cur() } }
trait St { type Tree: VT<Value = Self::Value>; type Value; fn tree(&self) -> Self::Tree; fn boxed(self) -> BS<Self::Value> where Self: Sized + 'static { BS(Arc::new(W(self))) } }
struct BS<T>(Arc<dyn St<Value = T, Tree = BVT<T>>>); struct W<S>(S);
impl<S: St> St for W<S> where S::Tree: 'static { type Tree = BVT<S::Value>; type Value = S::Value; fn tree(&self) -> Self::Tree { Box::new(self.0.tree()) } }
struct J(u8); struct JT(u8); impl VT for JT { type Value = u8; fn cur(&self) -> u8 { self.0 } } impl St for J { type Tree = JT; type Value = u8; fn tree(&self) -> JT { JT(self.0) } }
fn main() { println!("{}", J(3).boxed().0.tree().cur()); }
