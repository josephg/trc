// Traits of the library that `derive` finds under the name a `use` gives them.
use std::fmt::Debug as Shown;
use std::{clone::Clone as Twice, cmp::{Ord as Sorted, PartialOrd as Less}};

#[derive(Shown, Twice, PartialEq, Eq, Less, Sorted)]
struct Pair(u32, String);

fn main() {
    use std::hash::Hash as Hashed;
    #[derive(Hashed, Default, Shown)]
    struct Inner {
        a: u8,
    }
    let p = Pair(3, "x".to_string());
    println!("{:?} {:?} {}", p.clone(), Inner::default(), p < Pair(3, "y".into()));
    let mut l = [Pair(2, "b".into()), p];
    l.sort_by(|a, b| b.cmp(a));
    println!("{l:?}");
    println!("{}", std::collections::HashSet::<Inner>::new().len());
}
