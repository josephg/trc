// A reference to a field of a packed struct is right if the field needs no alignment, whatever its parameters are.
use std::marker::PhantomData;
trait Store { type Mem; }
impl Store for u32 { type Mem = u64; }
#[derive(Debug)]
struct Idx<R> { idx: u8, _ty: PhantomData<R> }
impl<R> Idx<R> { fn show(&self) -> String { format!("{:03b}", self.idx) } }
enum Either<R> { A(Idx<R>), B }
#[repr(C, packed)]
struct Ptr<T: Store, O> { ptr: *const T, bit: Idx<T::Mem>, both: ([Idx<O>; 2], Either<O>), _or: PhantomData<O> }
impl<T: Store, O> Ptr<T, O> {
    fn show(&self) -> String {
        let e = match &self.both.1 { Either::A(i) => i.show(), Either::B => "b".into() };
        let _ = (&self._or, self.ptr);
        format!("{} {} {e}", self.bit.show(), self.both.0[1].show())
    }
}
fn idx<R>(idx: u8) -> Idx<R> { Idx { idx, _ty: PhantomData } }
fn main() {
    let n = 7u32;
    for e in [Either::A(idx(6)), Either::B] {
        println!("{}", Ptr::<u32, String> { ptr: &n, bit: idx(5), both: ([idx(1), idx(2)], e), _or: PhantomData }.show());
    }
}
