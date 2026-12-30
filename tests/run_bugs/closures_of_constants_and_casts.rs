// Constants whose closures name each other; closures called where they stand; casts of empty arrays; a panic while a constant replaces a value.
use std::{ptr, task::{RawWaker, RawWakerVTable}};
const VT: RawWakerVTable = RawWakerVTable::new(|_| RW, |_| {}, |_| {}, |_| {});
const RW: RawWaker = RawWaker::new(ptr::null(), &VT);
#[derive(Clone, Copy, Debug)] #[repr(i32)] enum E { A = 1, B = 5 }
enum Big { I(Option<u64>), H(Vec<u64>) } impl Big { const Z: Big = Big::I(None);
 fn shrink(&mut self) { if let Big::H(xs) = self { if xs.len() < xs.capacity() / 2 { match **xs { [] => *self = Big::Z, [x] => *self = Big::I(Some(x)), _ => xs.shrink_to(xs.len() + 1) } } } } }
fn main() { let w = unsafe { std::task::Waker::from_raw(RW) }; let w2 = w.clone(); drop(w2); println!("{}", w.will_wake(&w));
 let t = || -> Result<u8, u8> { Ok(3) }(); println!("{t:?}");
 assert_eq!(&*Vec::<u32>::new(), &[] as &[u32]); let e: &[u8] = &[] as &[_]; println!("{}", e.len());
 let mut b = Big::H(Vec::with_capacity(9)); b.shrink(); println!("{}", matches!(b, Big::I(None))); let mut b = Big::H({ let mut v = Vec::with_capacity(9); v.push(7); v }); b.shrink(); println!("{}", matches!(b, Big::I(Some(7))));
 let r = std::panic::catch_unwind(|| { let f = E::B; panic!("{}", f as i32) }); println!("{:?}", r.unwrap_err().downcast_ref::<String>()); }
