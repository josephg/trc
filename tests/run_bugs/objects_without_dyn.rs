// edition: 2018
// Until edition 2021 `dyn` need not be written.
#![allow(bare_trait_objects)]
use std::fmt;
use std::fmt::Debug;
struct W(Vec<u8>);
impl fmt::Display for W { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { let f: &mut fmt::Write = f; for x in &self.0 { f.write_str(&x.to_string())?; } Ok(()) } }
struct Of<T: ?Sized>(Box<T>);
fn main() {
    let l: Vec<Box<Debug>> = vec![Box::new(1), Box::new("a")];
    let o: Of<Debug + Send> = Of(Box::new(2.5));
    let r = &3 as &Debug;
    let f: Box<Fn(u8) -> u8> = Box::new(|x| x + 1);
    println!("{} {:?} {:?} {:?} {} {}", W(vec![1, 2]), l, o.0, r, f(4), std::mem::size_of::<&Debug>() / std::mem::size_of::<usize>());
}
