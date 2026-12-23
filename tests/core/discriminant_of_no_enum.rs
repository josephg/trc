#![allow(enum_intrinsics_non_enums)]
// What is no enum has discriminant 0, and an enum without variants none that could be read.
use std::mem::discriminant as d;
enum Never {}
struct Two(u8, u64);
fn cast(e: Never) -> isize { e as isize }
fn same<T>(a: &T, b: &T) -> bool { println!("{:?}", d(a)); d(a) == d(b) }
#[inline(never)] fn opt(x: Option<Never>) -> isize { match x { Some(e) => cast(e), None => 7 } }
fn main() {
    println!("{}", same(&10, &300) & same(&"test", &"a") & same(&&5u8, &&6) & same(&Two(1, 2), &Two(3, 4)) & same(&[7u64; 3], &[1; 3]) & same(&Box::new(1), &Box::new(2)) & same(&'x', &'y') & same(&1.5, &2.5));
    println!("{} {}", same(&Some(1), &None), same(&Some(&1), &Some(&2)));
    println!("{}", opt(None));
}
