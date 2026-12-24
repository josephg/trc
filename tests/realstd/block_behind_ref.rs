// The value of a block behind `&mut` is only hinted at by the slice that is wanted.
fn g(x: &mut [u8]) -> usize { x[0] = 3; x.len() }
static mut Q: [u8; 4] = [0; 4];
fn main() { println!("{}", g(&mut unsafe { &mut *std::ptr::addr_of_mut!(Q) }[..])); let mut a = [1u8, 2]; println!("{}", g(&mut unsafe { &mut a[..] })); println!("{}", g(&mut { &mut a[..] })); println!("{}", g(&mut if a[0] == 3 { &mut a[..] } else { &mut a[1..] })); let mut v = vec![1u8]; println!("{} {:?}", g(&mut { &mut v }), v); }
