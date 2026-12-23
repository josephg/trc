fn main() { let f = || 1; println!("{}", f.call_once(())); }
