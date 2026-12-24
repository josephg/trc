struct S(String, u8, u8);
fn main() { let s = S(String::new(), 1, 2);
 match s { S(a, 1, _) | S(a, _, 1) if a.len() > 1 => drop(a), _ => {} }
 drop(s.0); //~ use of moved value
}
