// What Option, Result, RefCell, OnceCell, LazyCell and Borrow have beyond the everyday.
use std::borrow::{Borrow, BorrowMut};
use std::cell::{Cell, LazyCell, OnceCell, Ref, RefCell, RefMut};
use std::ops::{Bound, ControlFlow, RangeBounds};
struct D(&'static str); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn has<K: Borrow<str>>(k: K) -> usize { k.borrow().len() }
fn first<T: BorrowMut<[u8]>>(mut t: T) -> u8 { t.borrow_mut()[0] = 9; t.borrow()[0] }
fn bounds<R: RangeBounds<i32>>(r: R) { println!("{:?} {:?} {}", r.start_bound(), r.end_bound(), r.contains(&3)); }
fn main() {
    let mut o = Some(3);
    println!("{:?} {:?} {:?}", o.iter().next(), o.clone().iter_mut().map(|x| { *x += 1; *x }).next_back(), o.as_slice()); for x in &mut o { *x *= 2; } for x in &o { println!("{x}"); }
    println!("{:?}", o.take_if(|x| *x == 6)); println!("{:?}", o); println!("{:?}", o.get_or_insert(5)); println!("{:?}", o.get_or_insert_with(|| 6)); println!("{:?} {:?} {:?}", o.xor(None), Some(1).zip(Some('a')), Some((1, 2)).unzip());
    println!("{:?} {:?} {:?}", Some(&3).copied(), Some(&mut 4).cloned(), Some(Some(1)).flatten()); println!("{:?} {:?}", Some(Ok::<i32, ()>(1)).transpose(), Some(1).is_none_or(|x| x > 1));
    println!("{:?}", o.insert(7)); println!("{:?}", o.inspect(|x| println!("see {x}"))); println!("{:?} {:?} {:?}", Some(3) > None, Some(1).cmp(&Some(2)), None.or_else(|| Some(2)));
    let mut r: Result<i32, u8> = Ok(1); let e: Result<i32, u8> = Err(4);
    println!("{:?} {:?} {:?}", r.iter().next(), e.iter().next(), e.into_iter().count()); println!("{:?}", r.iter_mut().map(|x| { *x += 1; *x }).sum::<i32>()); println!("{} {} {} {}", r.is_ok_and(|x| x == 2), e.is_err_and(|x| x == 2), r.map_or_else(|e| e as i32, |x| x * 5), e.map_or(0, |x| x));
    println!("{:?} {:?} {:?} {:?}", r.and(e), e.or(r), r.as_ref().copied(), e.inspect_err(|x| println!("err {x}"))); println!("{:?} {:?} {:?}", Ok::<Option<i32>, ()>(None).transpose(), e.expect_err("no"), Ok::<&i32, ()>(&3).cloned());
    println!("{:?}", [Ok(()), Err('a'), Err('b')].into_iter().collect::<Result<(), _>>().map_err(|c: char| c as u32).or_else(|x| if x > 97 { Ok(()) } else { Err(x) }));
    // RefCell
    let c = RefCell::new((1, D("one")));
    { let (a, b) = (c.borrow(), c.borrow()); println!("{} {} {:?} {}", a.0, b.0, c.try_borrow_mut().is_err(), c.try_borrow().is_ok()); println!("{}", Ref::clone(&a).1.0); }
    { let mut m = c.borrow_mut(); m.0 = 2; println!("{} {:?}", c.try_borrow().is_err(), c.try_borrow().map(|x| x.0).map_err(|_| "busy")); }
    { let mut x = RefMut::map(c.borrow_mut(), |p| &mut p.0); *x += 5; } let one = Ref::map(c.borrow(), |p| &p.0); println!("{one} {:?}", *one); drop(one);
    println!("{}", c.replace((3, D("two"))).0); c.replace_with(|x| (x.0 + 1, D("three"))); println!("{}", c.borrow().0); println!("end {}", c.into_inner().0);
    let v = RefCell::new([1, 2, 3, 4]); { let (mut a, mut b) = RefMut::map_split(v.borrow_mut(), |x| x.split_at_mut(2)); a[0] = 7; b[1] = 8; } println!("{:?} {:?}", v, v.borrow()); let g = v.borrow_mut(); println!("{:?}", v); drop(g); let u: &RefCell<[i32]> = &v; println!("{}", u.borrow().len());
    let (a, b) = (RefCell::new(1), RefCell::new(2)); a.swap(&b); println!("{:?} {} {}", a, a > b, a.take());
    // Once and lazy
    let k = OnceCell::new(); println!("{:?} {} {:?} {:?} {:?}", k.get(), k.get_or_init(|| 5), k.set(6), k, k.clone().into_inner()); let n = Cell::new(0); let l = LazyCell::new(|| { n.set(n.get() + 1); 40 + n.get() }); println!("{:?}", l); println!("{} {} {} {}", n.get(), *l, *l + 1, n.get()); println!("{:?}", l);
    println!("{} {} {}", has("abc"), first([1u8, 2]), first(&mut [3u8, 4][..]));
    bounds(1..3); bounds(..=3); bounds((Bound::Excluded(3), Bound::Unbounded)); bounds(..); println!("{:?} {:?}", Bound::Included(&3).cloned(), Bound::Excluded(4).map(|x| x + 1));
    println!("{:?} {:?} {}", ControlFlow::<i32, u8>::Break(3).break_value(), ControlFlow::<i32, u8>::Continue(3).break_value(), ControlFlow::<i32>::Continue(()).is_continue()); println!("{:?}", ControlFlow::<i32, u8>::Break(3).map_break(|x| x + 1));
}
