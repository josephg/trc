fn main() { let l = [String::new(), String::new()]; let [a, _] = l; drop(a);
 let i = 1;
 println!("{}", l[i]); //~ use of partially moved value
}
