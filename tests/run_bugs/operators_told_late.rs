// edition: 2018
// Operators on types that only what follows tells, behind references too; `into_iter` of arrays before edition 2021; old ranges; values that are called.
#![allow(bare_trait_objects, ellipsis_inclusive_range_patterns, array_into_iter, boxed_slice_into_iter)]
fn num<T: std::ops::Neg<Output = T>>(t: T) -> T { -t }
fn make<T: Default>() -> T { T::default() }
fn main() {
    let a: u8 = 0 + &1; let b: f32 = &1.5 + &2.0; let c: u8 = &7 & &3; println!("{a} {b} {c} {}", std::mem::size_of_val(&(b * &2.0)));
    let n = make(); let m = -n; let _: i32 = n; println!("{m} {}", num(2.5));
    let n = make(); let m = !n; let r: &u8 = &n; println!("{m} {r}");
    let not = |i, a: &Vec<bool>| !a[i]; println!("{}", not(1, &vec![true, false]));
    let x = 0xf0u32; println!("{}", (0..8).filter(|i| x >> i & 1 != 0).count());
    let l: std::slice::Iter<'_, i32> = [1, 2].into_iter(); println!("{}", l.len());
    let b: Box<[String]> = vec!["a".to_string()].into(); for s in b.into_iter() { let s: &String = s; println!("{s}"); }
    println!("{:?}", [1u8, 5, 9].iter().map(|n| match n { 0...3 => 'a', 4...6 => 'b', _ => 'c' }).collect::<Vec<_>>());
    println!("{}", All.len());
    println!("{}", All().len());
}
struct All;
impl std::ops::Deref for All { type Target = fn() -> Vec<u8>; fn deref(&self) -> &fn() -> Vec<u8> { &(two as fn() -> Vec<u8>) } }
impl All { fn len(&self) -> usize { 7 } }
fn two() -> Vec<u8> { vec![1, 2] }
