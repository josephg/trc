// A field has the type of an item of an impl whose fns give `impl Trait`.
pub trait Component: Send + Sync + 'static {}
pub unsafe trait QueryData { type Item<'w, 's>; type State; fn each(state: &Self::State) -> impl Iterator<Item = &'_ u8>; }
unsafe impl<T: Component> QueryData for &T { type Item<'w, 's> = &'w T; type State = u8; fn each(state: &Self::State) -> impl Iterator<Item = &'_ u8> { std::iter::once(state) } }
unsafe impl<T: QueryData> QueryData for Option<T> { type Item<'w, 's> = Option<T::Item<'w, 's>>; type State = T::State; fn each(state: &Self::State) -> impl Iterator<Item = &'_ u8> { T::each(state) } }
pub struct Name(u64);
impl Component for Name where Self: Send + Sync + 'static {}
pub struct NameItem<'w, 's> { pub name: <Option<&'static Name> as QueryData>::Item<'w, 's>, pub e: u32 }
fn main() { let n = Name(1); let i = NameItem { name: Some(&n), e: 2 }; println!("{} {} {}", i.name.unwrap().0, i.e, <Option<&Name>>::each(&3).count()); }
