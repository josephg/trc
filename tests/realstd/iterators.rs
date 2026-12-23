// Methods of iterators with an `impl Trait` inside, in fns that are compiled while others are still checked.
fn runs(a: &[i32]) -> usize { a.iter().zip(a.iter().skip(1)).filter(|(x, y)| x > y).count() }
fn longest(a: &[&str]) -> Option<usize> { a.iter().map(|x| x.len()).max_by_key(|x| x % 5) }
fn all(a: &[i32]) -> (bool, Option<usize>, i32) { (a.iter().all(|x| *x > 0), a.iter().position(|x| *x == 5), a.iter().copied().filter(|x| x % 2 == 0).map(|x| x * x).sum()) }
fn chars(s: &str) -> String { s.chars().rev().filter(|c| c.is_alphabetic()).flat_map(|c| c.to_uppercase()).collect() }
fn main() { println!("{} {:?} {:?} {}", runs(&[3, 1, 2, 0, 5]), longest(&["a", "four", "sixsix"]), all(&[1, 2, 5, 4]), chars("h\u{e9}llo, 1 w\u{f6}rld")); }
