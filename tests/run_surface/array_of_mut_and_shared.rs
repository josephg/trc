// A `&mut` in an array is lent on as `&` when a later element is one, and is not moved.
use std::collections::BTreeMap;
fn js<T: std::fmt::Debug>(t: &T) -> String { format!("{t:?}") }
fn f(m: &mut BTreeMap<String, String>, id: &String, obj: &String) {
    if let Some(v) = m.get_mut(id) { let n = js(&vec![v, obj]); m.remove(id); m.insert(id.to_string(), n); }
}
fn main() {
    let mut m = BTreeMap::new(); m.insert("a".to_string(), "x".to_string()); f(&mut m, &"a".into(), &"o".into()); println!("{m:?}");
    let (mut a, b) = (1, 2); let r = &mut a; let l = [r, &b]; println!("{l:?}"); let r = &mut a; let l = vec![&b, r]; println!("{l:?}");
    let r = &mut a; let l = if b == 2 { r } else { &b }; println!("{l}");
    let (x, y) = (&mut 5, &mut 6); let s = &7; let l = [x, y, s]; println!("{l:?}");
    let (mut a, b) = (1, 2); let r = &mut a; let l = vec![r, &b]; println!("{l:?}");
    if let Some(v) = Some(&mut a) { let l = [v, &b, &3]; println!("{l:?}"); }
    let k = b; let l = [plus, less, |x| x * 2, less]; println!("{:?}", l.map(|f| f(10)));
    let (p, q) = ([1, 2], vec![3]); let l = [&p[..1], &p, &q]; println!("{l:?}");
}
fn plus(x: i32) -> i32 { x + 1 }
fn less(x: i32) -> i32 { x - 1 }
