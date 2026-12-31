// Elements before the last one become `&str` by a call of `deref`, each where it was made.
fn main() {
  let l: Vec<&str> = vec![&("a".repeat(4)), &("e".repeat(4)), "j"].into_iter().map(|s| s.to_string().leak() as &str).collect(); println!("{l:?}");
  let (p, q, r) = ("p".repeat(3), "q".repeat(3), "r".repeat(3)); let l = [&p, &q, &r, "s"]; println!("{l:?}"); let l = [&p, "s", &q, &r]; println!("{l:?}");
  let l = [&"a".repeat(3), &"b".repeat(3), &"c".repeat(3), "d", &"e".repeat(3)]; println!("{l:?}");
  let l = [&vec![1, 2], &vec![3], &[4, 5, 6][..]]; println!("{l:?}"); let l = [&Box::new(5), &Box::new(6), &7]; println!("{l:?}");
  for n in 0..3 { let (p, q) = ("p".repeat(2), "q".repeat(2)); let m = match n { 0 => &p, 1 => &q, _ => "s" }; println!("{m}"); let i = if n == 0 { &q } else if n == 1 { &p } else { "e" }; println!("{i}");
    let mut k = 0; let b: &str = loop { k += 1; if k == n { break &p; } if k == 2 { break &q; } if k > 2 { break "b"; } }; println!("{b}"); }
}
