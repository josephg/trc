// `mem::discriminant`, the rest of `NonNull`, escapes of strings, `cmp::min_by` and its like, arrays made of one value.
use std::{cmp, mem::{discriminant, Discriminant}, num::NonZeroUsize, ptr::{self, NonNull}};
enum A { X, Y(u32), Z { a: u8 } }
#[repr(u8)] #[derive(Clone, Copy)] enum B { P = 3, Q = 200 }
#[repr(i16)] enum C { N = -5, M(u8) = 7 }
enum One { Only(#[allow(dead_code)] u64) }
fn same<T>(a: &T, b: &T) -> bool { discriminant(a) == discriminant(b) }
fn of<T>(a: &T) -> Discriminant<T> { discriminant(a) }
const D: Discriminant<Option<u8>> = discriminant(&Some(3));
struct Dr; impl Drop for Dr { fn drop(&mut self) { println!("drop"); } }
struct Sum(u64); impl std::hash::Hasher for Sum { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0.wrapping_mul(31).wrapping_add(*x as u64); } } }
fn sum<T: std::hash::Hash>(x: &T) -> u64 { let mut h = Sum(0); x.hash(&mut h); h.0 }
fn main() {
    println!("{} {} {}", same(&A::Y(1), &A::Y(2)), same(&A::X, &A::Z { a: 1 }), discriminant(&A::Z { a: 0 }) == of(&A::Z { a: 9 }));
    println!("{:?} {:?} {:?} {:?} {:?}", of(&A::Y(0)), of(&B::P), discriminant(&B::Q), of(&C::N), of(&C::M(1)));
    println!("{:?} {:?} {:?} {:?}", of(&Some(&1)), of(&None::<&u8>), of(&Some(Some(true))), of(&One::Only(1)));
    println!("{} {}", D == discriminant(&Some(4)), D == discriminant(&None));
    let mut v = Some(1); let d = discriminant(&v); v = None; println!("{}", d == discriminant(&v)); println!("{}", same(&Some(Dr), &None));
    let mut a = [1u32, 2, 3, 4]; let p = NonNull::from(&mut a).cast::<u32>();
    unsafe {
        let q = p.add(3); println!("{} {} {} {}", q.offset_from(p), q.byte_offset_from(p), p.byte_add(8).read(), q.byte_sub(4).read_unaligned());
        p.write_volatile(9); p.copy_to(q, 1); q.swap(p.add(1)); println!("{} {} {}", p.read_volatile(), q.replace(8), p.is_aligned()); p.add(2).copy_from_nonoverlapping(p, 1);
        println!("{} {}", p.map_addr(|x| NonZeroUsize::new(x.get() + 4).unwrap()) == p.add(1), p.addr().get() == p.as_ptr() as usize);
    }
    println!("{a:?}"); println!("{:?}", NonNull::<u8>::without_provenance(NonZeroUsize::new(16).unwrap()));
    let s = "a\tb\n\"é'\u{301}\\\u{1f600}\u{200b}"; println!("{} {} {}", s.escape_debug(), s.escape_default(), s.escape_unicode()); println!("{:?}", "\u{301}x'".escape_debug().collect::<Vec<char>>()); println!("{:?}", s.escape_default().size_hint());
    println!("{} {} {} {}", cmp::min_by(-3, 2, |a: &i32, b: &i32| a.abs().cmp(&b.abs())), cmp::min_by_key(-3, 3, |x: &i32| x.abs()), cmp::max_by(-3, 3, |a: &i32, b: &i32| a.abs().cmp(&b.abs())), cmp::max_by_key(-3, 2, |x: &i32| x.abs()));
    println!("{:?} {:?}", std::array::repeat::<_, 3>(Box::new(5)), std::array::from_ref(&5)); let mut n = 1; std::array::from_mut(&mut n)[0] = 7; println!("{n}");
    println!("{}", sum(&NonNull::from(&n)) == sum(&(&n as *const i32))); let mut h = Sum(0); ptr::hash(&n, &mut h); println!("{}", h.0 == sum(&(&n as *const i32)));
}
