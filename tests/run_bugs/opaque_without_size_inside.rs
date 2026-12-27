// Fns that ask for the size behind their own result, and two that ask for that of each other.
use std::fmt::Debug;
use std::rc::Rc;
// The type behind the result is asked for while its own body is read.
fn deep(n: u32) -> Box<impl Debug + ?Sized> {
    if n > 0 {
        let inner = deep(n - 1);
        let lent = &*inner;
        println!("{n} {:?} {}", lent, std::mem::size_of_val(lent));
        let raw = Box::into_raw(inner);
        println!("{:?}", unsafe { &*raw });
        drop(unsafe { Box::from_raw(raw) });
    }
    let x: Box<[u32]> = (0..=n).collect();
    x
}
fn general<T: Debug + Clone>(n: usize, x: T) -> Rc<impl Debug + ?Sized> {
    if n > 0 {
        let inner = general(n - 1, x.clone());
        let again = Rc::clone(&inner);
        println!("{:?} {}", &*again, std::mem::size_of_val(&*inner));
    }
    let x: Rc<[T]> = vec![x; n].into();
    x
}
fn closure(n: u8) -> Box<impl Fn(u8) -> u8 + ?Sized> {
    if n > 0 {
        let f = closure(n - 1);
        let g = &*f;
        println!("{}", g(1));
    }
    let f: Box<dyn Fn(u8) -> u8> = Box::new(move |x| x + n);
    f
}
struct Tree { children: Vec<Tree>, name: String }
impl Tree {
    fn text(&self) -> Box<impl Debug + ?Sized> {
        for child in &self.children {
            let text = child.text();
            let text = &*text;
            println!("child {:?}", text);
        }
        let x: Box<str> = self.name.as_str().into();
        x
    }
}
trait Walk { fn walk(&self, n: u32) -> Box<impl Debug + ?Sized>; }
impl Walk for u8 {
    fn walk(&self, n: u32) -> Box<impl Debug + ?Sized> {
        if n > 0 { let x = self.walk(n - 1); println!("{:?}", &*x); }
        let x: Box<[u8]> = vec![*self; n as usize].into();
        x
    }
}
fn other() -> Box<impl Debug + ?Sized> { let x = first(); println!("{:?}", &*x); let y: Box<str> = "other".into(); y }
fn first() -> Box<impl Debug + ?Sized> { let y: Box<str> = "first".into(); y }
fn main() {
    println!("{:?}", &*deep(3));
    println!("{:?}", &*general(2, "x"));
    println!("{:?}", &*general(1, 7u64));
    println!("{}", closure(2)(5));
    let leaf = |name: &str| Tree { children: vec![], name: name.into() };
    println!("{:?}", &*Tree { children: vec![leaf("a"), leaf("bcd")], name: "root".into() }.text());
    println!("{:?}", &*5u8.walk(2));
    println!("{:?}", &*other());
    println!("{:?}", &*even(3));
}
fn even(n: u32) -> Box<impl Debug + ?Sized> { if n > 0 { let x = odd(n - 1); println!("{:?}", &*x); } let x: Box<str> = "even".into(); x }
fn odd(n: u32) -> Box<impl Debug + ?Sized> { if n > 0 { let x = even(n - 1); println!("{:?}", &*x); } let x: Box<[u32]> = vec![n].into(); x }
