#![deny(dangling_pointers_from_temporaries)]
use std::cell::Cell;
fn look(p: *const u8) -> bool { p.is_null() }
fn text() -> String { "a".into() }
struct Own;
impl Own { fn as_ptr(&self) -> *const u8 { std::ptr::null() } }
fn main() {
    let a = text().as_ptr(); //~ ERROR this creates a dangling pointer because temporary `String`
    let b = vec![1u8].as_ptr(); //~ ERROR this creates a dangling pointer because temporary `Vec<u8>`
    let c = (text() + "b").as_ptr(); //~ ERROR this creates a dangling pointer because temporary `String`
    let d = Box::new([1u8, 2]).as_ptr(); //~ ERROR this creates a dangling pointer because temporary `Box<[u8; 2]>`
    let e = Cell::new(1u8).as_ptr(); //~ ERROR this creates a dangling pointer because temporary `Cell<u8>`
    let kept = text();
    let f = kept.as_ptr();
    let g = Own.as_ptr();
    let h = "a".as_ptr();
    println!("{} {}", look(text().as_ptr()), look({ text().as_ptr() }));
    println!("{}", look({ let p = text().as_ptr(); p })); //~ ERROR this creates a dangling pointer because temporary `String`
    println!("{:?}", [a, b, c, d, e as *const u8, f, g, h].len());
}
