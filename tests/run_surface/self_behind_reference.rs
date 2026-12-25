// `self` by a reference to something around the type: its lifetime is the one for the result, if there is no other.
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
struct Item { name: String, below: Option<Arc<Item>> }
impl Item {
    fn name(self: &Arc<Item>) -> &str { &self.name }
    fn own(self: &Rc<Self>) -> &str { &self.name }
    fn pinned(self: &Pin<Box<Self>>, _n: u32) -> &String { &self.name }
    fn down(self: &Arc<Item>) -> impl Iterator<Item = &Arc<Item>> { std::iter::successors(Some(self), |m| m.below.as_ref()) }
    fn named<'a>(self: &'a Arc<Item>) -> &str { let _: &'a Arc<Item> = self; &self.name }
}
fn main() {
    let low = Arc::new(Item { name: "low".into(), below: None });
    let top = Arc::new(Item { name: "top".into(), below: Some(low) });
    println!("{} {}", top.name(), top.named());
    println!("{:?}", top.down().map(|m| m.name()).collect::<Vec<_>>());
    println!("{}", Rc::new(Item { name: "rc".into(), below: None }).own());
    println!("{}", Box::pin(Item { name: "pin".into(), below: None }).pinned(1));
}
