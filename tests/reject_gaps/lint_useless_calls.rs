#![deny(for_loops_over_fallibles, map_unit_fn, unused_allocation, function_casts_as_integer)]
fn sort(l: &mut Vec<u8>) { l.sort(); }
trait Kept { fn kept(&self); }
impl Kept for Box<u8> { fn kept(&self) {} }
fn main() {
    for x in Some(1) { println!("{x}"); } //~ ERROR for loop over an `Option`
    for x in &"1".parse::<u8>() { println!("{x}"); } //~ ERROR for loop over a `Result`
    for x in Some(1).iter() { println!("{x}"); }
    let mut l = vec![vec![2, 1], vec![1]];
    let _ = l.iter_mut().map(sort);
    l.iter_mut().map(sort); //~ ERROR `Iterator::map` call that discard the iterator's values
    let _ = l.iter().map(|x| x.len());
    println!("{}", Box::new([1]).len()); //~ ERROR unnecessary allocation
    Box::new(1u8).kept();
    println!("{}", sort as usize > 0); //~ ERROR direct cast of function item into an integer
    println!("{}", sort as fn(&mut Vec<u8>) as usize > 0);
}
