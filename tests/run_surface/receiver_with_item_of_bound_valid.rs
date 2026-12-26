
 pub trait Qd<'d> { type K; } pub trait Qu: for<'d> Qd<'d> {} impl<Q> Qu for Q where Q: for<'d> Qd<'d> {} pub struct Q1; impl<'d> Qd<'d> for Q1 { type K = &'d u8; } pub struct Q3<Q, D>(Q, D); pub struct Q4<Q, D>(Q, D);
 impl<'m, Q: Qu> Q3<Q, <Q as Qd<'m>>::K> { fn by_ref(&self) -> &'m u8 { &1 } fn by_value(self) -> &'m u8 { &1 } fn named(self: &Self) -> &'m u8 { &1 } } impl<'m, Q: for<'d> Qd<'d>> Q4<Q, <Q as Qd<'m>>::K> { fn by_ref(&self) -> &'m u8 { &1 } fn by_value(self) -> &'m u8 { &1 } fn named(self: &Self) -> &'m u8 { &1 } }
fn a() {}
fn b<'d>(q: Q3<Q1, &'d u8>) -> &'d u8 { q.by_ref() }
fn d<'d>(q: Q3<Q1, &'d u8>) -> &'d u8 { q.by_value() }
fn f<'d>(q: Q4<Q1, &'d u8>) -> &'d u8 { q.by_ref() }
fn h<'d>(q: Q4<Q1, &'d u8>) -> &'d u8 { q.by_value() }
fn j<'d>(q: Q4<Q1, &'d u8>) -> &'d u8 { q.named() }
fn main() {}
