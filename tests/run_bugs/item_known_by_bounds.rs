// That `T` lives as long as `&mut Self::Output` is known in `index_mut`, though only a bound on `I` tells that this is
// `T` (faer).
use std::ops::{Index, IndexMut};

pub trait View<'a, _Outlives = &'a Self> {
    type Target;
    fn view(&'a self) -> Self::Target;
}
pub trait ViewMut<'a, _Outlives = &'a Self> {
    type Target;
    fn view_mut(&'a mut self) -> Self::Target;
}
pub struct Ref<'a, T>(&'a [T]);
pub struct Mut<'a, T>(&'a mut [T]);
impl<'a, T> Ref<'a, T> {
    fn at(self, i: usize) -> &'a T {
        &self.0[i]
    }
}
impl<'a, T> Mut<'a, T> {
    fn at_mut(self, i: usize) -> &'a mut T {
        &mut self.0[i]
    }
}
impl<'a, T> View<'a> for Mut<'_, T> {
    type Target = Ref<'a, T>;
    fn view(&'a self) -> Ref<'a, T> {
        Ref(self.0)
    }
}
impl<'a, T> ViewMut<'a> for Mut<'_, T> {
    type Target = Mut<'a, T>;
    fn view_mut(&'a mut self) -> Mut<'a, T> {
        Mut(self.0)
    }
}

pub struct Col<I>(I);
impl<T, I: for<'a> View<'a, Target = Ref<'a, T>>> Index<usize> for Col<I> {
    type Output = T;
    fn index(&self, i: usize) -> &Self::Output {
        self.0.view().at(i)
    }
}
impl<T, I> IndexMut<usize> for Col<I>
where
    I: for<'a> View<'a, Target = Ref<'a, T>> + for<'a> ViewMut<'a, Target = Mut<'a, T>>,
{
    fn index_mut(&mut self, i: usize) -> &mut Self::Output {
        self.0.view_mut().at_mut(i)
    }
}

fn main() {
    let mut numbers = [1, 2, 3];
    let mut col = Col(Mut(&mut numbers));
    col[1] += 5;
    println!("{} {}", col[0], col[1]);
}
