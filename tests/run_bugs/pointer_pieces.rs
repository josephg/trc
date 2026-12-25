// Pointers in constants that are copied in pieces.
use std::mem::{size_of, transmute, MaybeUninit};
type Byte = MaybeUninit<u8>;

const unsafe fn copy<T>(to: *mut T, from: *const T) {
    let mut i = 0;
    while i < size_of::<T>() { unsafe { *(to as *mut Byte).add(i) = *(from as *const Byte).add(i); } i += 1; }
}
const unsafe fn backwards<T>(to: *mut T, from: *const T) {
    let mut i = size_of::<T>();
    while i > 0 { i -= 1; unsafe { (to as *mut Byte).add(i).write((from as *const Byte).add(i).read()); } }
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
struct Entry { tag: u8, name: &'static str, next: Option<&'static Entry>, f: fn(u32) -> u32 }
fn twice(x: u32) -> u32 { 2 * x }
const LAST: Entry = Entry { tag: 1, name: "last", next: None, f: twice };
const FIRST: Entry = Entry { tag: 2, name: "first", next: Some(&LAST), f: twice };

static COPIED: Entry = unsafe { let mut e = MaybeUninit::<Entry>::uninit(); copy(e.as_mut_ptr(), &FIRST); e.assume_init() };
static MOVED: Entry = unsafe { let mut e = LAST; backwards(&mut e, &FIRST); e };

// With an offset into the object.
const SECOND: &u16 = unsafe { let l: &'static [u16; 3] = &[7, 8, 9]; let p = &l[1]; let mut q = &l[0]; copy(&mut q, &p); q };

// Two halves that change places and come back.
#[cfg(target_pointer_width = "64")] type Half = MaybeUninit<u32>;
#[cfg(target_pointer_width = "32")] type Half = MaybeUninit<u16>;
const HALVES: &str = unsafe {
    let [a, b, c, d]: [Half; 4] = transmute("halves");
    let turned = [d, c, b, a];
    transmute([turned[3], turned[2], turned[1], turned[0]])
};

// What is left of a pointer that is overwritten does no harm.
const OVER: u32 = unsafe { let mut p = &5u32; *(&raw mut p as *mut u8) = 1; p = &6; *p };

// Bytes that are copied by the library, whatever the type of the pointers says.
const BYTES: &str = unsafe {
    let (from, mut to) = ("bytes", "");
    std::ptr::copy_nonoverlapping((&raw const from).cast::<u8>(), (&raw mut to).cast::<u8>(), 3);
    std::ptr::copy_nonoverlapping((&raw const from).cast::<u8>().add(3), (&raw mut to).cast::<u8>().add(3), size_of::<&str>() - 3);
    to
};
static SWAPPED: (&str, &str) = unsafe { let mut p = ("one", "two"); let (a, b) = (&raw mut p.0 as *mut [Byte; 16], &raw mut p.1 as *mut [Byte; 16]); if size_of::<&str>() == 16 { std::ptr::swap(a, b); } p };

fn main() {
    println!("{} {} {} {}", COPIED.tag, COPIED.name, COPIED.next.unwrap().name, (COPIED.f)(4));
    println!("{} {} {} {}", MOVED.tag, MOVED.name, MOVED.next.unwrap().name, (MOVED.f)(5));
    println!("{SECOND} {HALVES} {OVER} {BYTES} {SWAPPED:?}");
}
