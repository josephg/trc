trait St { type Tree; type Value; fn tree(&self) -> Self::Tree; } struct BS<T>(Box<dyn St<Value = T, Tree = Vec<T>>>); struct BR<T>(Box<dyn St<Tree = Vec<T>, Value = T>>);
struct J; impl St for J { type Tree = Vec<u8>; type Value = u8; fn tree(&self) -> Vec<u8> { vec![1] } }
fn a() -> BR<u8> { BR(Box::new(J)) } fn b() -> BS<u8> { BS(Box::new(J)) }
fn main() { println!("{}", a().0.tree().len()); println!("{}", b().0.tree().len()); }
