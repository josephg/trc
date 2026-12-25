// flags: -O
// A string from an arm whose type was open lies in the place of the variable: there must be room for both words.
trait Make: Sized { fn make(n: u32) -> Self; }
#[inline(never)] fn good<T: Make>(n: u32) -> Result<T, u32> { if n == 0 { Err(n) } else { Ok(T::make(n)) } }
impl Make for &'static str { fn make(n: u32) -> Self { ["abc", "de"][n as usize % 2] } }
#[inline(never)] fn a(n: u32) -> Result<&'static str, u32> { let f = || { let v = if n < 5 { good(n)? } else { "text" }; Ok(v) }; f() }
#[inline(never)] fn b(n: u32) -> Result<&'static str, u32> { let f = || { let v = 'b: { if n < 5 { break 'b good(n)?; } "text" }; Ok::<_, u32>(v) }; f() }
fn main() { for n in [9, 1, 2, 0] { println!("{:?} {:?}", a(n), b(n)); } }
