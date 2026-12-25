fn main() { let l = vec![(String::new(), String::new())];
 for (a, _) in l { drop(a);
  drop(a); //~ use of moved value
 } }
