//! Programs of `designs/body/borrowck.md`, by the names that they have there. What the reader tells of each is compared
//! with `solve/src/tests/told.txt`, or, for those that need scopes, with `told.txt` beside this file. Those that rustc
//! refuses for their borrows can't stand here: their texts are in `refused.rs`, and here is a function of that name with
//! the same parameters and closures.
use crate::option::Option::{self, Some};

pub struct String {
    len: usize,
}
impl crate::ops::drop::Drop for String {
    fn drop(&mut self) {}
}
impl String {
    pub fn new() -> String {
        String { len: 0 }
    }
    pub fn push(&mut self, c: char) {}
}
pub struct Vec<T> {
    len: usize,
    first: T,
}
impl<T> crate::ops::drop::Drop for Vec<T> {
    fn drop(&mut self) {}
}
impl<T> Vec<T> {
    pub fn len(&self) -> usize {
        self.len
    }
}
pub struct P {
    n: usize,
    s: String,
}
pub struct S;
pub fn eat<T>(value: T) {}
pub fn drop<T>(value: T) {}
pub fn id<T>(value: T) -> T {
    value
}
pub fn with_n(n: usize, p: P) {}
pub fn with_p(p: P, n: usize) {}
pub fn number_first(n: i32, p: &mut i32) {}
pub fn number_last(p: &mut i32, n: i32) {}
pub fn both(v: &mut Vec<usize>, n: usize) {}

pub fn copy_field_then_move(p: P) {
    with_n(p.n, p)
}
pub fn move_then_copy_field(p: P) {
    loop {}
}
pub fn copy_then_mut(mut x: i32) {
    number_first(x, &mut x)
}
pub fn mut_then_copy(mut x: i32) {
    loop {}
}
pub fn reborrow_arg_two_phase(r: &mut Vec<usize>) {
    both(r, r.len())
}
pub fn explicit_mut_arg(mut v: Vec<usize>) {
    loop {}
}
pub fn unit_struct_moved_twice() {
    loop {}
}
pub fn false_edge(y: &mut (bool, bool)) {
    loop {}
}
pub fn const_condition() {
    loop {}
}
pub fn while_true() -> i32 {
    loop {}
}
pub fn loop_() -> i32 {
    let x;
    loop {
        x = 1;
        break;
    }
    x
}
pub fn dead_code_after_return() {
    let mut x = 1;
    let r = &mut x;
    return;
    x = 2;
    eat(r);
}
pub fn arms_made_shared<'a>(c: bool, a: &'a mut i32, b: &'a i32) {
    let r: &i32 = match c {
        true => a,
        false => b,
    };
    eat(r);
    eat(a);
}
pub fn unique_capture(x: &mut i32) {
    let c = || *x = 1;
}
pub fn unique_capture_ok(x: &mut i32) {
    let mut c = || *x = 1;
    c();
    eat(x);
}
pub fn capture_part(mut p: P) {
    let c = || p.n + 1;
    p.s.push('a');
    c();
}
pub fn capture_only_wild(x: String) {
    let r = &x;
    let c = || {
        let _ = r;
    };
    drop(x);
    c();
}

// Those that need scopes, or places that are only looked at.
pub fn scope_end_no_drop() {
    loop {}
}
pub fn temp_end_no_drop() {
    loop {}
}
pub fn let_wild_of_place(x: String) {
    loop {}
}
pub fn match_wildcard_only(x: String) {
    loop {}
}
pub fn statement_reads_place() {
    loop {}
}
pub fn not_mut_in_loop() {
    loop {
        let x;
        x = 1;
        eat(x);
    }
}
// Those with lifetimes.
pub fn written_type<'a>(x: &'a u8) {
    loop {}
}
pub fn cast<'a>(x: &'a u8) {
    loop {}
}
pub fn for_static<T: 'static>() {}
pub fn turbofish<'a>(x: &'a u8) {
    loop {}
}
pub fn closure_param_named_life<'a>(a: &'a u8) {
    let c = |x: &'a u8, y: &u8| {};
    c(a, a);
}
/// More than one name, and one that stands for something else.
pub struct Lent<'a, T>(&'a T);
pub type Forever<'a> = Lent<'a, &'static u8>;
impl<'a, T> Lent<'a, T> {
    pub fn new(of: &'a T) -> Lent<'a, T> {
        Lent(of)
    }
    pub fn names_and_aliases<'b>(self, of: &'b u32) {
        let own: &'a T = self.0;
        let again: Self = Lent(own);
        let there: (&'b u32, &'_ T) = (of, own);
        let alias: Option<Forever<'b>> = Option::None;
        let same: fn(&'b u8, &u8) = any();
        let new = Lent::<'b, u32>::new(of);
    }
}
/// The order of two ends, one of which has a drop.
pub fn ends_beside_drops() {
    let r;
    let s = String::new();
    let x = 1;
    r = (&x, &s);
}
/// A jump leaves two scopes.
pub fn left_by_break(c: bool) {
    loop {
        let x = 1;
        {
            let y = 2;
            if c {
                break;
            }
        }
    }
}
/// The reader finds the names that some body here uses.
fn names<'a>(x: &mut i32, v: &mut Vec<usize>, y: &'a u8) {
    for_static::<u8>();
    let of: Option<&'a u8> = Some(y);
    with_p(any(), v.len());
    number_last(x, 1);
    both(v, 1);
    let s = S;
    eat(id(1));
    drop(1);
}
fn any<T>() -> T {
    loop {}
}
