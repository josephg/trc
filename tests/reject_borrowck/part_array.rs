fn main() { let l = [String::new(), String::new()]; let [a, _] = l; drop(a);
 let [_, b] = l; drop(b);
 let [c, _] = l; //~ use of moved value
 drop(c); }
