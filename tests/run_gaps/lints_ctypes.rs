// Types that C knows, in all the forms that the lints about them accept.
#![deny(improper_ctypes, improper_ctypes_definitions)]
#![allow(dead_code)]
use std::ffi::{c_char, c_int, c_void};
use std::marker::PhantomData;
use std::num::NonZeroU32;
use std::ptr::NonNull;

#[repr(C)]
struct Point { x: i32, y: f64, next: *mut Point }
#[repr(transparent)]
struct Handle<'a>(*mut c_void, PhantomData<&'a ()>);
#[repr(C)]
union Word { whole: u32, bytes: [u8; 4] }
#[repr(u8)]
#[derive(Clone, Copy)]
enum Color { Red = 1, Green = 2 }
#[repr(C)]
struct Opaque { private: [u8; 0] }
#[repr(C)]
struct Table { call: Option<extern "C" fn(*mut Table, c_int) -> c_int>, color: Color, last: u8 }
struct Mine { name: String }

extern "C" {
    fn strlen(s: *const c_char) -> usize;
    fn never_there(a: Option<&Point>, b: Option<NonNull<c_void>>, c: Option<NonZeroU32>, d: Handle, e: Word, f: *const Opaque, g: &mut Table, h: *const [u8; 4], i: Option<Box<u32>>) -> *const ();
    fn never_returns(code: c_int) -> !;
    static never_read: c_int;
}

extern "C" fn twice(t: *mut Table, x: c_int) -> c_int { let _ = t; x * 2 }
// A pointer that comes back to us may be to anything.
extern "C" fn count(m: &Mine, extra: Option<&mut Vec<u8>>, b: Box<Mine>) -> usize { m.name.len() + extra.map_or(0, |v| v.len()) + b.name.len() }
extern "C" fn generic<T>(x: T) -> T { x }
extern "C" fn color(c: Color) -> Color { match c { Color::Red => Color::Green, Color::Green => Color::Red } }

fn main() {
    let mut t = Table { call: Some(twice), color: Color::Red, last: 0 };
    let f = t.call.unwrap();
    println!("{}", f(&mut t, 21));
    println!("{}", unsafe { strlen(c"four".as_ptr()) });
    println!("{}", count(&Mine { name: "abc".into() }, Some(&mut vec![1, 2]), Box::new(Mine { name: "d".into() })));
    println!("{} {}", generic(5u8), color(Color::Red) as u8);
}
