// A destructor may change what its type has a pointer to: a borrow of that must end before the variable does.
struct S(Box<u32>);
struct Resets<'a>(&'a mut S);
impl Drop for Resets<'_> {
    fn drop(&mut self) {
        self.0.0 = Box::new(0);
    }
}
struct Plain<'a>(&'a mut S);
fn returned<'a>(v: Resets<'a>) -> &'a S {
    &*v.0 //~ ERROR borrow may still be in use when destructor runs
}
fn in_tuple<'a>(v: (Resets<'a>, u8)) -> &'a S {
    let r: &'a S = &*v.0.0; //~ ERROR borrow may still be in use when destructor runs
    r
}
fn in_box<'a>(v: Box<Resets<'a>>) -> &'a Box<u32> {
    &v.0.0 //~ ERROR borrow may still be in use when destructor runs
}
fn in_block(s: &mut S) -> u32 {
    let r;
    {
        let w = Resets(s);
        r = &*w.0; //~ ERROR borrow may still be in use when destructor runs
    }
    *r.0
}
fn plain<'a>(v: Plain<'a>) -> &'a S {
    &*v.0
}
fn boxed_plain<'a>(v: Box<Plain<'a>>) -> &'a S {
    &*v.0
}
fn soon(s: &mut S) -> u32 {
    let w = Resets(s);
    let r = &*w.0;
    *r.0
}
fn copied<'a>(v: (Resets<'a>, &'a u32)) -> &'a u32 {
    &*v.1
}
fn main() {
    let mut s = S(Box::new(1));
    println!("{}", plain(Plain(&mut s)).0);
    println!("{}", boxed_plain(Box::new(Plain(&mut s))).0);
    println!("{} {}", soon(&mut s), in_block(&mut s));
    println!("{}", copied((Resets(&mut s), &3)));
    println!("{}", returned(Resets(&mut s)).0);
    println!("{}", in_tuple((Resets(&mut s), 1)).0);
    println!("{}", in_box(Box::new(Resets(&mut s))));
}
