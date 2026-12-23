// The value of `?` whose type is known only from where it goes, in a body with something to drop.
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn a(x: u32) -> Option<u16> { u16::checked_add(1, x.try_into().ok()?) }
fn id(x: u16, y: u16) -> u16 { x + y }
fn b(x: u32) -> Option<u16> { let _d = D(1); Some(id(1, x.try_into().ok()?)) }
fn c(x: u32) -> Result<u8, std::num::TryFromIntError> { let _d = D(2); let y: u8 = 1 + u8::min(x.try_into()?, 9); Ok(y) }
fn d(x: Option<D>) -> Option<u8> { fn t(d: D, n: u8) -> u8 { d.0 + n } Some(t(x?, 3u32.try_into().ok()?)) }
fn e(x: &[u32]) -> Option<(u8, i64)> { let _d = D(3); Some(((*x.first()?).try_into().ok()?, (*x.get(1)?).try_into().ok()?)) }
fn main() {
    println!("{:?} {:?}", a(8), a(70000));
    println!("{:?} {:?}", b(8), b(70000));
    println!("{:?} {:?}", c(8), c(300).is_err());
    println!("{:?} {:?}", d(Some(D(4))), d(None));
    println!("{:?} {:?}", e(&[1, 2]), e(&[1]));
}
