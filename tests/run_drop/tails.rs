// Values without a size: how large they are, and what their drop does, also when something in them panics.
use std::cell::Cell;
use std::mem::{align_of_val, size_of_val, ManuallyDrop};
use std::panic::{catch_unwind, AssertUnwindSafe};

struct D(u8);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
        if self.0 >= 100 {
            panic!("at {}", self.0)
        }
    }
}
trait Name {
    fn name(&self) -> String;
}
impl Name for D {
    fn name(&self) -> String {
        format!("D{}", self.0)
    }
}
#[repr(align(32))]
struct Wide(D);
impl Name for Wide {
    fn name(&self) -> String {
        format!("wide {} at {}", self.0 .0, self as *const Wide as usize % 32)
    }
}
impl Name for u8 {
    fn name(&self) -> String {
        format!("u8 {self}")
    }
}
struct Plain<T: ?Sized> {
    a: D,
    b: u8,
    c: T,
}
struct Own<T: ?Sized> {
    a: D,
    c: T,
}
impl<T: ?Sized> Drop for Own<T> {
    fn drop(&mut self) {
        println!("own drop of {} bytes", size_of_val(&self.c))
    }
}
#[repr(C, packed(2))]
struct Packed<T: ?Sized + Copyish> {
    a: u8,
    c: ManuallyDrop<T>,
}
trait Copyish {}
impl Copyish for [u32] {}
impl Copyish for [u32; 3] {}

fn sizes<T: ?Sized>(t: &T) {
    println!("{} {}", size_of_val(t), align_of_val(t))
}
fn caught(f: impl FnOnce()) {
    println!("panics: {}", catch_unwind(AssertUnwindSafe(f)).is_err())
}

fn main() {
    let named: Box<Plain<dyn Name>> = Box::new(Plain { a: D(1), b: 2, c: Wide(D(3)) });
    sizes(&*named);
    println!("{} {}", named.c.name(), named.b);
    drop(named);
    let small: Box<Plain<dyn Name>> = Box::new(Plain { a: D(4), b: 5, c: 6u8 });
    sizes(&*small);
    println!("{}", small.c.name());
    drop(small);
    let nested: Box<Own<Plain<dyn Name>>> = Box::new(Own { a: D(7), c: Plain { a: D(8), b: 9, c: Wide(D(10)) } });
    sizes(&*nested);
    println!("{}", nested.c.c.name());
    drop(nested);
    let slice: Box<Own<[D]>> = Box::new(Own { a: D(11), c: [D(12), D(13)] });
    sizes(&*slice);
    drop(slice);
    let none: Box<Plain<[D]>> = Box::new(Plain { a: D(14), b: 15, c: [] });
    sizes(&*none);
    drop(none);
    let text: Box<str> = "text".into();
    sizes(&*text);
    let packed: &Packed<[u32]> = &Packed { a: 1, c: ManuallyDrop::new([2u32, 3, 4]) };
    sizes(packed);
    println!("{}", packed.a);
    let object: Box<dyn Name> = Box::new(D(16));
    println!("{}", object.name());
    drop(object);
    if cfg!(target_family = "wasm") {
        return;
    }
    std::panic::set_hook(Box::new(|_| {}));
    // The others are dropped all the same.
    caught(|| drop::<Box<[D]>>(Box::new([D(20), D(101), D(21), D(22)])));
    caught(|| drop::<Box<Plain<[D]>>>(Box::new(Plain { a: D(23), b: 0, c: [D(102), D(24)] })));
    let count = Cell::new(0);
    struct Counts<'a>(&'a Cell<u32>);
    impl Drop for Counts<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1)
        }
    }
    drop::<Box<[Counts]>>((0..1000).map(|_| Counts(&count)).collect());
    println!("{}", count.get());
}
