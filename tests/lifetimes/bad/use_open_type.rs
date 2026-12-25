fn main() { let mut s = String::new(); let mut l = Vec::new(); if s.is_empty() { l.push(&s); }
 s.push('a');
 println!("{}", l.len()); }
