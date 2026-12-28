use lab::*; fn main() { let a = Some(1); let b: Option<u8> = None; let r = match (a, b) { (Some(x), None) => x, (_, Some(_)) => 0, (None, None) => 2 }; show!(r); }
