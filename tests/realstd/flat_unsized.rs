// Small fns of the library whose arguments have no size, or whose result is of a class that only the types tell, taken into other library fns when the image is made.
use std::cell::{Cell, RefCell};
use std::fmt::Debug;
use std::mem::{self, ManuallyDrop, MaybeUninit};
use std::pin::Pin;
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::sync::Arc;

struct Tail<T: ?Sized> { head: u16, tail: T }
trait Count { fn get(&self) -> usize; }
struct Counter(usize);
impl Count for Counter { fn get(&self) -> usize { self.0 } }
struct Loud(&'static str);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0) } }
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(align(16))]
struct Wide([u8; 5]);

#[inline(never)]
fn sizes<T: ?Sized>(p: &T) -> (usize, usize, usize) {
    let n = NonNull::from(p);
    let raw: *const T = n.as_ptr().cast_const();
    (mem::size_of_val(p), mem::align_of_val(unsafe { &*raw }), raw.cast::<u8>() as usize - p as *const T as *const u8 as usize)
}
/// `T` with and without a size through the same generic fns.
#[inline(never)]
fn boxed<T: ?Sized + Debug>(b: Box<T>) -> String {
    let raw = Box::into_raw(b);
    let n = unsafe { NonNull::new_unchecked(raw) };
    let b = unsafe { Box::from_raw(n.as_ptr()) };
    format!("{b:?}")
}
#[inline(never)]
fn there_and_back<T: Copy, const N: usize>(a: [T; N]) -> [T; N] {
    let l: [MaybeUninit<T>; N] = a.map(MaybeUninit::new);
    let v: Vec<T> = l.iter().map(|x| unsafe { x.assume_init() }).collect();
    let mut i = a.into_iter();
    let first = i.next();
    assert_eq!(i.len(), N.saturating_sub(1));
    assert_eq!(first.is_some(), N != 0);
    match v.try_into() { Ok(a) => a, Err(_) => unreachable!() }
}
#[inline(never)]
fn parts<T: Copy + Debug + PartialEq>(l: &mut [T]) {
    let n = l.len();
    let p = ptr::slice_from_raw_parts_mut(l.as_mut_ptr(), n);
    assert_eq!(p.len(), n);
    assert_eq!(unsafe { &*p }.iter().rev().count(), n);
    let (a, b) = l.split_at_mut(n / 2);
    if let (Some(x), Some(y)) = (a.first_mut(), b.last_mut()) { mem::swap(x, y); }
    let beyond = l.get_mut(..n + 1).is_none();
    println!("{:?} {:?} {beyond}", l.get(1), l.get(1..n - 1));
    println!("{:?}", l.iter().skip(1).step_by(2).collect::<Vec<_>>());
}

fn main() {
    println!("{:?} {:?} {:?}", sizes(&7u32), sizes("four"), sizes(&[1u16, 2, 3][..]));
    let d: &dyn Debug = &Wide([1; 5]);
    println!("{:?}", sizes(d));
    let t: &Tail<[u32]> = &Tail { head: 3, tail: [4, 5, 6] };
    println!("{:?} {} {:?}", sizes(t), t.head, &t.tail);
    let t: &Tail<dyn Debug> = &Tail { head: 9, tail: Wide([2; 5]) };
    println!("{:?} {} {:?}", sizes(t), t.head, &t.tail);

    println!("{} {} {}", boxed(Box::new(1u8)), boxed::<[i64]>(vec![1, -2].into()), boxed::<str>("abc".into()));
    println!("{} {}", boxed::<dyn Debug>(Box::new(Some(2.5f32))), boxed(Box::new(())));

    println!("{:?} {:?}", there_and_back([1u8, 2, 3]), there_and_back([1.5f64, 2.5]));
    println!("{:?} {:?}", there_and_back([(1u8, "a"), (2, "b")]), there_and_back([Wide([1, 2, 3, 4, 5]); 3]));
    println!("{:?} {:?}", there_and_back::<u64, 0>([]), there_and_back([(); 4]));

    parts(&mut [1u8, 2, 3, 4]); parts(&mut ["a", "b", "c"]); parts(&mut [Wide([0; 5]), Wide([1; 5])]);
    // No size: as many as it says.
    println!("{} {:?}", [(); 7].iter().count(), [(); 3].iter().rev().next());

    let r: Rc<[Cell<u8>]> = Rc::from(vec![Cell::new(1), Cell::new(2)]);
    r[1].set(9);
    println!("{:?} {}", Rc::clone(&r), Rc::strong_count(&r));
    let a: Arc<dyn Debug + Send + Sync> = Arc::new("arc"); println!("{:?} {}", a, Arc::ptr_eq(&a, &a.clone()));
    let c: Box<RefCell<[Loud]>> = Box::new(RefCell::new([Loud("one"), Loud("two")]));
    println!("{}", c.borrow().len());
    // Here it is no parameter that may have no size, but an associated type.
    let mut p: Pin<Box<dyn Count>> = Box::pin(Counter(4));
    println!("{} {} {}", p.get(), p.as_ref().get_ref().get(), Pin::as_mut(&mut p).get());
    let mut c = Counter(3); let q = Pin::new(&mut c); let q: Pin<&mut dyn Count> = q; println!("{} {}", q.get(), Pin::new("abc").len());
    let m = ManuallyDrop::new(Loud("never")); println!("{}", m.0);
    let two: (Loud, u8) = unsafe { mem::transmute_copy(&ManuallyDrop::new((Loud("copied"), 1u8))) };
    drop(two.0);
}
