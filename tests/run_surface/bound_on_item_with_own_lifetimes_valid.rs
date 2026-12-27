pub trait Sp { type St; type Item<'w, 's>: Sp<St = Self::St>; } pub struct Lo<'s, T: 'static>(&'s mut T); impl<'a, T: 'static> Sp for Lo<'a, T> { type St = T; type Item<'w, 's> = Lo<'s, T>; } pub struct Qu<'w, 's, T: 'static>(&'w T, &'s T); impl<T: 'static> Sp for Qu<'_, '_, T> { type St = T; type Item<'w, 's> = Qu<'w, 's, T>; } pub struct Dy<'w, 's>(&'w u8, &'s u8); impl<'w, 's> Dy<'w, 's> { pub fn dm<'a, T: Sp>(&'a mut self) -> Option<T> where T::Item<'static, 'static>: Sp<Item<'a, 'a> = T> + 'static { None } pub fn di<'a, T: Sp>(&'a mut self) -> Option<T> where T::Item<'static, 'static>: Sp<Item<'w, 'a> = T> + 'static { None } }
fn a1(mut p: Dy) { let _q: Qu<u8> = p.dm().unwrap(); }
fn a2(mut p: Dy) { let _q = *p.dm::<Lo<u8>>().unwrap().0; }
fn a3<'a>(p: &'a mut Dy) -> Qu<'a, 'a, u8> { p.dm().unwrap() }
fn a5<'a, 'w>(p: &'a mut Dy<'w, 'a>) -> Qu<'w, 'a, u8> { p.di().unwrap() }
fn main() {}
