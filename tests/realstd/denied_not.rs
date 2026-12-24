// flags: --edition 2024
// What looks like something that rustc denies and is not, or is allowed.
use std::{cell::{Cell, UnsafeCell}, mem::{self, ManuallyDrop}, ptr, sync::{Mutex, MutexGuard, atomic::{AtomicU8, Ordering}}};

struct Loud(&'static str);
impl Drop for Loud { fn drop(&mut self) { println!("dropped {}", self.0); } }

static mut COUNT: u32 = 0;
static mut LIST: [u32; 3] = [1, 2, 3];
static mut PAIR: (u32, &[u32]) = (4, &[5, 6]);
static mut TEXT: Option<&str> = Some("text");

#[repr(C, align(4))] struct Aligned(u8);
#[repr(align(4))] struct AlignedRust(u8);
#[repr(packed)] struct Packed(Aligned);
#[repr(C, packed)] struct PackedC(AlignedRust);
#[repr(C, packed)] struct Behind(*const Aligned, u8);

enum Kind { Value(u8) }
trait Has { type Value; fn get(&self) -> <Self as Has>::Value; }
impl Has for Kind { type Value = u8; fn get(&self) -> <Self as Has>::Value { match self { Self::Value(x) => *x } } }
struct Plain;
impl Has for Plain { type Value = u8; fn get(&self) -> Self::Value { 9 } }

fn copied<T: Copy>(a: T) { drop(ManuallyDrop::new(a)); }
fn kind<T>(a: &T) -> mem::Discriminant<T> { mem::discriminant(a) }
fn cell(a: &UnsafeCell<u8>) { unsafe { *(a as *const UnsafeCell<u8> as *mut u8) = 3; } }
fn celled(a: &Cell<u8>) { unsafe { *(a as *const Cell<u8> as *mut u8) += 1; } }
fn from_mut(a: &mut u8) { unsafe { *(a as *mut u8 as *const u8 as *mut u8) += 1; } }
fn read_only(a: &u8) -> u8 { unsafe { *(a as *const u8 as *mut u8) } }
fn len(a: *const Vec<u8>) -> usize { unsafe { (&*a).len() + (&(&*a)[1..]).len() } }
fn first(a: *const [u8]) -> u8 { unsafe { (*a)[0] } }
struct Set { bits: [u8; 4] }
fn bits<const N: usize>(a: *const Set, b: *const [u8; N]) -> usize { unsafe { (*a).bits.get(1).copied().unwrap() as usize + (*b).len() } }
fn guard(m: &Mutex<u8>) -> MutexGuard<'_, u8> { m.lock().unwrap() }

#[allow(static_mut_refs, let_underscore_lock, invalid_reference_casting, invalid_null_arguments, dangerous_implicit_autorefs, undropped_manually_drops)]
fn allowed(a: &AtomicU8, p: *const Vec<u8>) {
    let m = Mutex::new(1);
    let _ = m.lock();
    unsafe {
        println!("{:?} {} {}", &COUNT, LIST.len(), (*p).len());
        let _: &mut u8 = &mut *(a as *const AtomicU8 as *mut u8);
        if COUNT > 99 { ptr::write(ptr::null_mut(), 1u8); }
    }
    drop(ManuallyDrop::new(Loud("never")));
}

fn main() {
    let n = AtomicU8::new(1);
    allowed(&n, &vec![1, 2]);
    unsafe {
        COUNT += 1;
        let _ = COUNT & LIST[0];
        let a = &raw const LIST;
        let b = &raw mut PAIR.0;
        *b += (*a)[1];
        println!("{} {} {} {} {}", { COUNT }, { LIST[2] }, { PAIR.0 }, PAIR.1[0], { TEXT }.is_some());
        let _: () = ptr::read(ptr::null());
        ptr::write::<[u8; 0]>(ptr::null_mut(), []);
    }
    copied(1);
    let mut held = ManuallyDrop::new(Loud("held"));
    unsafe { ManuallyDrop::drop(&mut held); }
    drop(Loud("plain"));
    println!("{} {}", kind(&1) == kind(&2), mem::discriminant(&Some(1)) == mem::discriminant(&None));
    let (a, b, mut c) = (UnsafeCell::new(1), Cell::new(1), 1);
    cell(&a); celled(&b); from_mut(&mut c);
    println!("{} {} {c} {} {} {}", a.into_inner(), b.get(), read_only(&4), len(&vec![1, 2, 3]), first(&[7, 8]));
    println!("{}", bits(&Set { bits: [1, 2, 3, 4] }, &[1, 2]));
    let m = Mutex::new(5);
    let _ = guard(&m).leading_zeros();
    let _guard = m.lock();
    let _ = m.try_lock().is_ok();
    println!("{} {} {}", Kind::Value(6).get(), Plain.get(), n.load(Ordering::Acquire));
    println!("{} {}", mem::size_of::<Packed>() + mem::size_of::<PackedC>(), mem::size_of::<Behind>() - mem::size_of::<usize>());
    println!("{:?} \u{202e}", [1, 2, 3].as_chunks::<2>());
}
thread_local! { #[unsafe(no_mangle)] static LOCAL: Cell<u8> = const { Cell::new(1) }; }
