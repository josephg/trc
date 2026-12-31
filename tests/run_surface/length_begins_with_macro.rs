// The length of an array begins with a macro call and goes on behind it.
macro_rules! b { () => { b"abc" } } macro_rules! n { ($e:expr) => { $e } }
fn main() { const S: [u8; b!().len()] = *b!(); const T: [u8; n!(b"ab").len()] = *b"ab"; const U: [u8; { concat!("a", "b").len() }] = [1; 2]; const W: [u8; concat!("a", "b").len()] = [1; 2];
 const V: usize = 114; println!("{} {} {} {V}", S.len(), T.len(), U.len()); }
