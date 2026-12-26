// A change behind a pointer that `Deref` or `Index` led to lends all of the outer value as mutable.
use std::ops::{Deref, DerefMut};
struct Inner {
    raw: *mut [u8; 2],
    other: u8,
}
struct Guard<T>(T);
impl<T> Deref for Guard<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T> DerefMut for Guard<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}
fn no_mut(guard: Guard<Inner>) {
    unsafe {
        *guard.raw = [1, 2]; //~ ERROR
    }
}
fn no_mut_index(list: Vec<*mut u8>) {
    unsafe {
        *list[0] = 1; //~ ERROR
    }
}
fn shared(list: &Vec<*mut u8>) {
    unsafe {
        *list[0] = 1; //~ ERROR
    }
}
fn lent(mut guard: Guard<Inner>) {
    let other = &guard.other;
    unsafe {
        *guard.raw = [1, 2]; //~ ERROR
    }
    println!("{other}");
}
fn by_method(mut guard: Guard<Inner>) {
    let other = &guard.other;
    unsafe {
        (*guard.raw).swap(0, 1); //~ ERROR
    }
    println!("{other}");
}
fn main() {}
