use lab::*; fn main() { let v = (0..0).map(|_: u8| Default::default()).collect::<Vec<_>>(); let f = |x| { let _g = &v; x }; let r: u8 = f(1); let k: &Vec<u16> = &v; show!(r, k.len()); }
