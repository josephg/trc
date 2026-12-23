// The only sign of a value that needs drop is a method that has the name of one of ours.
struct J(u8); impl J { fn join(&self) -> u8 { self.0 } }
fn main() { more(); let j = J(3); assert!(j.join() == 3); let a = [[1, 2], [3, 4]]; let v = a.join(&9); assert!(v.len() == 5); }
fn more() { let a = [1, 2, 3]; let r: &[i32] = &a; let f = <[i32]>::to_vec; assert!(f(&a)[2] == 3); let c = || r.repeat(2); assert!(c().len() == 6); }
