use lab::*; #[derive(PartialEq, Clone, Copy)] enum K { A, B(u8) } #[derive(PartialEq, Clone)] struct P { k: K, s: String }
fn main() { let p = P { k: K::B(2), s: String::from("s") }; let q = p.clone(); show!(p == q, p.k == K::A, p.k != K::B(3)); let k = p.k; let j = k; show!(j == k, Some(1) == None, (1, "a").1 == "a", vec![1] == vec![1]); }
