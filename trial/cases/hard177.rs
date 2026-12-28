use lab::*; fn main() { let mut s = String::from("a"); s += "b"; s.push('c'); let t = s + "d" + &String::from("e"); show!(t, t == "abcde"); }
