pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a2<'a>(o: &'a &'a u8) -> &'a u8 { unsafe { std::ptr::read(o) } }
fn a3<'a>(o: &'a mut &'a u8, x: &'a u8) { unsafe { std::ptr::write(o, x) } }
fn a6<'a>(o: &'a &'a u8) -> *const &'static u8 { o as *const &'a u8 as *const &'static u8 }
fn a8<'a>(o: &'a &'a u8) -> *const &'static u8 { o as *const _ as *const _ }
fn a11<'a>(o: &'a mut &'a u8) -> *mut &'a u8 { o }
fn a13<'a>(o: &'a mut &'a u8) -> *const &'static u8 { o as *mut _ as *const _ }
fn a16<'a>(o: *mut &'a u8) -> *const &'static u8 { o as *const _ }
fn a17<'a>(o: *mut &'a u8) -> *const &'static u8 { o as *const &'static u8 }
fn a19<'a>(o: &'a [&'a u8; 3]) -> *const [&'a u8] { o }
fn a24<'a>(o: &'a &'a u8) -> Hl<&'a u8> { Hl { p: o } }
fn a25<'a>(o: &'a u8) -> *const u8 { let s = String::new(); let r = &s; let p: *const &String = &r; std::ptr::null() }
fn a26(v: &mut Vec<String>) { let p: *mut Vec<String> = v; v.push(String::new()); unsafe { (*p).clear(); } }
fn a27<'a>(v: &mut Vec<&'a u8>, x: &'a u8) { let p: *mut Vec<&u8> = v; v.push(x); unsafe { (*p).clear(); } }
fn a28<'a>(v: &mut &'a [u8]) { let p = std::ptr::addr_of_mut!(*v); v.len(); unsafe { *p = &[]; } }
fn a34<'a>(o: &'a u8) -> &'static u8 { unsafe { std::ptr::read(&o as *const &'a u8 as *const &'static u8) } }
fn a35<'a>(o: &'a u8) -> &'static u8 { unsafe { *(&o as *const &'a u8 as *const &'static u8) } }
fn a38<'a>(o: *const &'a u8) -> *const &'static u8 { o as *const _ }
fn a39<'a>(o: *const &'a u8) -> *const &'static u8 { o as *const &'static u8 }
fn a40<'a>(o: &'a In<'a>) -> &'a In<'static> { unsafe { &*(o as *const _ as *const In<'static>) } }
fn a41<'a>(o: &'a In<'a>) -> &'a In<'static> { unsafe { &*(o as *const In<'_> as *const _) } }
fn a42<'a, T>(o: &'a T) -> &'a [u8] { unsafe { std::slice::from_raw_parts(o as *const T as *const u8, 1) } }
fn a43<'a>(o: &'a mut [&'a u8]) -> *mut &'a u8 { o as *mut [&'a u8] as *mut &'a u8 }
fn a44<'a>(o: &'a mut In<'a>) -> *mut std::ffi::c_void { o as *mut _ as *mut std::ffi::c_void }
fn a45<'a>(o: &'a In<'a>) -> usize { o as *const In<'a> as usize + o as *const _ as usize }
fn a46(mut v: Vec<&u8>) { let p = &raw mut v; v.len(); unsafe { (*p).clear(); } let q = &raw const v; v.push(&1); unsafe { (*q).len(); } }
fn a47<'a>(mut v: &'a [u8]) -> *mut &'a [u8] { let p = &raw mut v; v = &[]; p }
fn a49<'a>(v: &mut &'a [u8]) -> *mut &'a [u8] { let p = &raw mut *v; *v = &[]; p }
fn a52() -> *const &'static u8 { let p; { let x = 1u8; let r = &x; p = &raw const r as *const u8; } p as *const &'static u8 }
fn main() {}
