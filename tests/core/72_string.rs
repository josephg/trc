use std::borrow::Cow; use std::fmt::Write; use std::str::FromStr;
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)] struct P { name: String, tags: Vec<String> }
struct D(i32); impl std::fmt::Display for D { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "D<{}>", self.0) } }
fn main() {
  let mut s = String::from("héllo"); s.push('!'); s.push_str(" wörld"); s += "?"; println!("{s} {} {:?} {}", s.len(), s.char_indices().rev().nth(2), s.capacity() >= s.len());
  println!("{:?} {:?}", s.pop(), s.remove(1)); s.insert(1, 'é'); s.insert_str(0, ">>"); println!("{s}"); s.truncate(5); println!("{s:?}");
  println!("{}", format!("{:>5}|{:<5}|{:^5}|{:05.1}", 1, "ab", 'c', 2.25)); let t = format!("plain"); println!("{t}{}", format!("{t}{t}"));
  println!("{} {} {} {} {} {}", 5.to_string(), (-128i8).to_string(), u128::MAX.to_string(), i64::MIN.to_string(), true.to_string(), 'x'.to_string()); println!("{} {}", D(3).to_string(), "abc".to_string() + &String::from("def"));
  println!("{:?} {:?}", ["a", "b", "c"].concat(), ["a", "b", "c"].join(", ")); println!("{}", vec![String::from("x"), String::from("yz")].join("--"));
  println!("{} {} {}", "Straße ΑΣ ΣΑ".to_lowercase(), "straße ŉ".to_uppercase(), "aBc".to_ascii_uppercase()); println!("{} {}", "aXbXc".replace('X', "--"), "aXbXc".replacen("X", "", 1)); println!("{}", "ab".repeat(4));
  let c: String = "hello".chars().rev().collect(); println!("{c}"); let c: String = vec!["a", "b"].into_iter().collect(); println!("{c}"); let c: String = ["x", "yy"].iter().map(|s| s.to_string()).collect(); println!("{c}");
  println!("{:?} {:?}", String::from_utf8(vec![0xff, 65]), String::from_utf8(vec![66, 65]).unwrap()); println!("{} {:?}", String::from_utf8_lossy(&[72, 0xff, 105]), String::from_utf16(&[0x48, 0xD83D, 0xDE00]));
  println!("{:?}", String::from_utf16(&[0xD800])); let e = String::from_utf8(vec![65, 0xc3]).unwrap_err(); println!("{e}"); println!("{:?}", e.into_bytes());
  let mut w = String::new(); write!(w, "{}-{}", 1, 2).unwrap(); writeln!(w).unwrap(); println!("{w:?}"); let m: Cow<str> = "abc".into(); let m2 = m.clone() + "d"; println!("{m} {m2} {}", m2 == "abcd"); let mut m3 = m; m3.to_mut().push('z'); println!("{m3}");
  let mut d = String::from("abcdef"); let x: String = d.drain(1..3).collect(); println!("{x} {d}"); d.retain(|c| c != 'e'); d.replace_range(1..2, "XYZ"); println!("{d}"); println!("{:?}", d.split_off(2)); 
  println!("{:?}", String::from_str("q")); let b: Box<str> = "boxed".into(); println!("{b} {}", b.clone().into_string()); let v: Vec<u8> = String::from("ab").into(); println!("{v:?}"); let bs: Box<str> = String::from("k").into_boxed_str(); println!("{bs}");
  let mut p = vec![P { name: "b".into(), tags: vec!["t".to_owned()] }, P::default()]; p.sort(); println!("{p:#?}"); println!("{}", p[0] < p[1]); println!("{:?}", "a b  c".split(' ').map(String::from).collect::<Vec<_>>());
  match s.as_str() { ">>hé" => println!("m"), o => println!("{o}") } fn f(s: &str) -> usize { s.len() } println!("{} {}", f(&s), &s[1..2]); println!("{}", s == ">>hé" && ">>hé" == s && *"x" != s); println!("{:?}", "1,2,x".split(',').map(|x| x.parse::<i32>().map_err(|e| e.to_string())).collect::<Vec<_>>());
  println!("{:?}", s.into_bytes()); let mut z = String::with_capacity(10); z.extend(['a', 'b']); z.extend(["cd", "e"]); z.extend(vec![String::from("f")]); println!("{z} {}", z.to_uppercase()); println!("{:?}", z.chars().map(|c| c.to_string()).collect::<Vec<String>>().concat()); println!("{:?}", std::fmt::format(format_args!("{}", 1))); z.clear(); println!("{:?} {}", z, z.is_empty()); }
