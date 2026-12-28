use lab::*; fn main() { let o: Option<Vec<u8>> = (0..4).map(|x| if x < 9 { Some(x) } else { None }).collect(); show!(o.is_some()); let v = o.unwrap(); show!(v); }
