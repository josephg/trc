// What a derive makes of `struct Q<C: Component> { component: &'static C }`, as bevy_ecs does: `<&'static C as QueryData>::Item<'w, 's>`
// has its own lifetimes first, whatever comes first in the text.
#![allow(warnings)]
use std::marker::PhantomData;
pub trait Component: Send + Sync + 'static {}
pub struct Cfg<T: Component>(PhantomData<T>); pub struct St(u8);
pub struct Acc<'a>(&'a St);
pub struct Fe<'w, T: Component>(&'w [u8], Option<&'w T>);
impl<'w, T: Component> Clone for Fe<'w, T> { fn clone(&self) -> Self { Fe(self.0, self.1) } }
pub unsafe trait WorldQuery {
    type Fetch<'w>: Clone; type State: Send + Sync + Sized;
    fn shrink_fetch<'wlong: 'wshort, 'wshort>(f: Self::Fetch<'wlong>) -> Self::Fetch<'wshort>;
    unsafe fn init_fetch<'w, 's>(w: &'w [u8], s: &'s Self::State) -> Self::Fetch<'w>;
}
pub unsafe trait QueryData: WorldQuery {
    type ReadOnly: QueryData<State = <Self as WorldQuery>::State>; type Item<'w, 's>;
    fn shrink<'wlong: 'wshort, 'wshort, 's>(item: Self::Item<'wlong, 's>) -> Self::Item<'wshort, 's>;
    unsafe fn fetch<'w, 's>(state: &'s Self::State, fetch: &mut Self::Fetch<'w>) -> Option<Self::Item<'w, 's>>;
    fn iter_access(state: &Self::State) -> impl Iterator<Item = Acc<'_>>;
}
pub trait Release: QueryData { fn release_state<'w>(item: Self::Item<'w, '_>) -> Self::Item<'w, 'static>; }
unsafe impl<T: Component> WorldQuery for &T {
    type Fetch<'w> = Fe<'w, T>; type State = St;
    fn shrink_fetch<'wlong: 'wshort, 'wshort>(f: Self::Fetch<'wlong>) -> Self::Fetch<'wshort> { f }
    unsafe fn init_fetch<'w, 's>(w: &'w [u8], s: &'s St) -> Fe<'w, T> { Fe(w, None) }
}
unsafe impl<T: Component> QueryData for &T {
    type ReadOnly = Self; type Item<'w, 's> = &'w T;
    fn shrink<'wlong: 'wshort, 'wshort, 's>(item: Self::Item<'wlong, 's>) -> Self::Item<'wshort, 's> { item }
    unsafe fn fetch<'w, 's>(state: &'s Self::State, fetch: &mut Self::Fetch<'w>) -> Option<Self::Item<'w, 's>> { fetch.1 }
    fn iter_access(state: &Self::State) -> impl Iterator<Item = Acc<'_>> { std::iter::once(Acc(state)) }
}
impl<T: Component> Release for &T { fn release_state<'w>(item: Self::Item<'w, '_>) -> Self::Item<'w, 'static> { item } }
fn main() {
    struct Q<C> where C: Component { component: &'static C }
    struct QItem<'w, 's, C> where C: Component { component: <&'static C as QueryData>::Item<'w, 's> }
    struct QFetch<'w, C> where C: Component { fieldcomponent: <&'static C as WorldQuery>::Fetch<'w>, marker: &'w () }
    struct QState<C: Component> { fieldcomponent: <&'static C as WorldQuery>::State }
    impl<'w, C> Clone for QFetch<'w, C> where C: Component { fn clone(&self) -> Self { Self { fieldcomponent: self.fieldcomponent.clone(), marker: &() } } }
    unsafe impl<C> WorldQuery for Q<C> where C: Component {
        type Fetch<'w> = QFetch<'w, C>; type State = QState<C>;
        fn shrink_fetch<'wlong: 'wshort, 'wshort>(fetch: <Q<C> as WorldQuery>::Fetch<'wlong>) -> <Q<C> as WorldQuery>::Fetch<'wshort> {
            QFetch { fieldcomponent: <&'static C>::shrink_fetch(fetch.fieldcomponent), marker: &() }
        }
        unsafe fn init_fetch<'w, 's>(w: &'w [u8], s: &'s Self::State) -> <Self as WorldQuery>::Fetch<'w> {
            QFetch { fieldcomponent: <&'static C>::init_fetch(w, &s.fieldcomponent), marker: &() }
        }
    }
    unsafe impl<C> QueryData for Q<C> where C: Component {
        type ReadOnly = Self; type Item<'w, 's> = QItem<'w, 's, C>;
        fn shrink<'wlong: 'wshort, 'wshort, 's>(item: Self::Item<'wlong, 's>) -> Self::Item<'wshort, 's> {
            QItem { component: <&'static C>::shrink(item.component) }
        }
        unsafe fn fetch<'w, 's>(state: &'s Self::State, fetch: &mut <Self as WorldQuery>::Fetch<'w>) -> Option<Self::Item<'w, 's>> {
            Some(QItem { component: <&'static C>::fetch(&state.fieldcomponent, &mut fetch.fieldcomponent)? })
        }
        fn iter_access(state: &Self::State) -> impl core::iter::Iterator<Item = Acc<'_>> {
            std::iter::empty().chain(<&'static C>::iter_access(&state.fieldcomponent))
        }
    }
    impl<C> Release for Q<C> where C: Component, for<'a> &'static C: Release {
        fn release_state<'w>(item: Self::Item<'w, '_>) -> Self::Item<'w, 'static> {
            QItem { component: <&'static C>::release_state(item.component) }
        }
    }
}
