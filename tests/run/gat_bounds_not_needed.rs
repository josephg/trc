// Associated types with lifetimes for which rustc asks no `where Self: 'a`.
trait Bound { type Item<'a> where Self: 'a; fn get(&self) -> Self::Item<'_>; }
trait Some1 { type Item<'a>; fn get(&self) -> Self::Item<'_>; fn of<'a>(x: &'a u8) -> Self::Item<'a>; }
trait Other { type Item<'a>; fn get<'a>(&self, x: &'a u8) -> Self::Item<'a>; }
trait Given { type Item<'a>; fn take(&self, x: Self::Item<'_>) -> u8; }
trait Always: 'static { type Item<'a>; fn get(&self) -> Self::Item<'_>; }
trait Fixed { type Item<'a>; fn get(&self) -> Self::Item<'static>; }
trait None1 { type Item<'a>; fn get(&self) -> u8 { 9 } }
struct S(u8);
impl Bound for S { type Item<'a> = &'a u8 where Self: 'a; fn get(&self) -> &u8 { &self.0 } }
impl Some1 for S { type Item<'a> = &'a u8; fn get(&self) -> &u8 { &self.0 } fn of<'a>(x: &'a u8) -> &'a u8 { x } }
impl Other for S { type Item<'a> = &'a u8; fn get<'a>(&self, x: &'a u8) -> &'a u8 { x } }
impl Given for S { type Item<'a> = &'a u8; fn take(&self, x: &u8) -> u8 { *x + self.0 } }
impl Always for S { type Item<'a> = &'a u8; fn get(&self) -> &u8 { &self.0 } }
impl Fixed for S { type Item<'a> = &'a u8; fn get(&self) -> &'static u8 { &8 } }
impl None1 for S { type Item<'a> = &'a u8; }
fn main() {
    let s = S(3);
    println!("{} {} {}", Bound::get(&s), Some1::get(&s), <S as Some1>::of(&4));
    println!("{} {} {}", Other::get(&s, &5), s.take(&6), Always::get(&s));
    println!("{} {}", Fixed::get(&s), None1::get(&s));
}
