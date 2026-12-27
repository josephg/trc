fn main() { let v = vec![]; }
fn a() { let o: Vec<_> = "5".split(',').map(|x| x.parse().unwrap()).collect(); }
fn b() { let x = "5".parse().unwrap(); }
fn c() { println!("{}", "5".parse().unwrap()); }
fn d() { let n = [1, 2].iter().sum(); }
