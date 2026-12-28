// What may be used while something else of the same variable is borrowed.
use std::ops::AddAssign;
#[derive(Clone, Copy, Debug, Default)]
struct V(u8);
impl AddAssign<u8> for V { fn add_assign(&mut self, n: u8) { self.0 += n; } }
impl AddAssign for V { fn add_assign(&mut self, v: V) { self.0 += v.0; } }
#[derive(Default, Debug)]
struct W { a: V, b: V, l: Vec<V> }
fn id<T>(x: T) -> T { x }
fn first() -> &'static u8 { let ref x = 5; x }
fn arm() -> &'static u8 { match 6 { ref m => m } }
fn slices<'a>(mut x: &'a [&'a [u8]], y: &'a [&'a [u8]], c: bool) -> u8 { x[{ x = y; 0 }][1] + x[1][if c { x = y; return 1; } else { 0 }] }
fn main() {
    let mut v = vec![1u8, 2, 3];
    v.push(v.len() as u8);
    let mut b = Box::new(v);
    b.push(b.len() as u8);
    let s: &mut [u8] = &mut b;
    s.swap(s.len() - 1, 0);
    assert_eq!(s, [4, 2, 3, 3, 1]);
    let mut w = W { l: vec![V(1), V(2)], ..W::default() };
    w.a += w.a;
    w.a += w.l[1];
    w.l[0] += w.a;
    w.b += w.b.0;
    let i = w.l.len() - 1;
    w.l[i] += 1;
    assert_eq!(format!("{w:?}"), "W { a: V(2), b: V(0), l: [V(3), V(3)] }");
    let mut t = String::from("a");
    t += &t.clone();
    let mut l = vec![t.clone(), t];
    let x = l[0].clone();
    l[1] += &x;
    assert_eq!((l, *first(), *arm()), (vec!["aa".to_string(), "aaaa".to_string()], 5, 6));
    let mut n = 0;
    let mut f = |k: usize| { n += k; n };
    let k = f(1);
    assert_eq!(f(k), 2);
    assert_eq!(slices(&[&[1, 2], &[3, 4]], &[&[5, 6], &[7, 8]], false), 13);
    let ref a @ Some(ref b) = Some(id(7)) else { return };
    assert_eq!((a, b), (&Some(7), &7));
}
