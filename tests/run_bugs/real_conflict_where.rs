use std::ops::Sub; use std::marker::PhantomData;
#[derive(Clone, Copy)] struct B1; #[derive(Clone, Copy)] struct U<A, B> { a: A, b: B } 
trait Get<I> { type O; fn get(&self, i: &I) -> Self::O; }
impl<Un, Bn, Ui, Bi> Get<U<Ui, Bi>> for U<Un, Bn> where U<Ui, Bi>: Copy + Sub<B1>, Un: Get<<U<Ui, Bi> as Sub<B1>>::Output> {
    type O = <Un as Get<<U<Ui, Bi> as Sub<B1>>::Output>>::O;
    fn get(&self, i: &U<Ui, Bi>) -> Self::O { self.a.get(&(*i - B1)) } }
struct T; impl Get<u8> for T { type O = u32; fn get(&self, i: &u8) -> u32 { *i as u32 } }
impl Sub<B1> for U<u8, u8> { type Output = u8; fn sub(self, _: B1) -> u8 { self.a - self.b } }
fn main() { let _p: PhantomData<u8> = PhantomData; println!("{}", U { a: T, b: () }.get(&U { a: 7u8, b: 2u8 })); }
