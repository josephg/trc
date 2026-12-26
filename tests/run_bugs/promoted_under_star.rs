// `&*X(..)` with `Deref` borrows a constant, which is there for ever, as `&X(..)` is.
use std::ops::{Deref, DerefMut};

#[repr(align(64))]
struct Align<T>(T);

impl<T> Deref for Align<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Align<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

struct Named {
    list: [u8; 3],
}

impl Deref for Named {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.list
    }
}

const TWO: Align<u8> = Align(2);

trait Has {
    const IT: Align<u8>;
}

impl Has for u8 {
    const IT: Align<u8> = Align(3);
}

fn constants<T: Has>() -> (&'static u8, &'static u8) {
    (&*TWO, &*T::IT)
}

fn first(bytes: &[u8]) -> Result<&u8, String> {
    bytes.first().ok_or(String::new())
}

fn forever() -> (&'static [u8; 2], &'static [u8]) {
    (&*Align([1, 2]), &*Named { list: [7, 8, 9] })
}

/// Each call has a value of its own to write to.
fn written(by: u8) -> [u8; 2] {
    let place = &mut *Align([5, 6]);
    place[0] += by;
    let copy = *place;
    (*Align([5, 6])).swap(0, 1);
    *Align([5u8, 6]) = [by, by];
    *Align { 0: 5u8 } = by;
    copy
}

fn main() {
    let result = first(&*Align([4, 5, 6]));
    println!("{:?}", result.unwrap());
    println!("{:?} {:?}", forever(), forever());
    println!("{:?} {:?}", written(1), written(2));
    println!("{:?}", constants::<u8>());
    let n = 3;
    println!("{:?}", &*Align([n, 1]));
}
