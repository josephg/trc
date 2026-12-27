// E0499
pub trait Sp { type St; type Item<'w, 's>: Sp<St = Self::St>; } pub struct Lo<'s, T: 'static>(&'s mut T); impl<'a, T: 'static> Sp for Lo<'a, T> { type St = T; type Item<'w, 's> = Lo<'s, T>; } pub struct Qu<'w, 's, T: 'static>(&'w T, &'s T); impl<T: 'static> Sp for Qu<'_, '_, T> { type St = T; type Item<'w, 's> = Qu<'w, 's, T>; } pub struct Dy<'w, 's>(&'w u8, &'s u8); impl<'w, 's> Dy<'w, 's> { pub fn dm<'a, T: Sp>(&'a mut self) -> Option<T> where T::Item<'static, 'static>: Sp<Item<'a, 'a> = T> + 'static { None } pub fn di<'a, T: Sp>(&'a mut self) -> Option<T> where T::Item<'static, 'static>: Sp<Item<'w, 'a> = T> + 'static { None } }
fn a7(mut p: Dy) { let q: Qu<u8> = p.dm().unwrap(); let r: Qu<u8> = p.dm().unwrap(); q.0; } //~ ERROR
fn main() {}
