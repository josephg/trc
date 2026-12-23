use std::borrow::Cow; use std::fmt::Write as _; use std::collections::TryReserveError;
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)] struct P { name: String, tags: Vec<String>, o: Option<Box<str>> }
fn cow(s: &str) -> Cow<'_, str> { if s.contains(' ') { Cow::Owned(s.replace(' ', "_")) } else { Cow::Borrowed(s) } }
fn words(s: &str) -> Vec<&str> { s.split_whitespace().collect() }
fn main() {
    let mut s = String::from("héllo wörld"); s.push('!'); s.push_str(" ok"); println!("{s} {} {}", s.len(), s.chars().count());
    println!("{:?} {:?}", s.pop(), s.remove(1)); s.insert(1, 'é'); s.insert_str(0, ">>"); println!("{s:?} {:>20}|{:<20}|{:^20}|", s, s, s);
    println!("{} {}", s.to_uppercase(), s.to_lowercase()); println!("{:?}", s.find("wör")); println!("{:?}", s.char_indices().filter(|x| !x.1.is_ascii()).collect::<Vec<_>>());
    let t = s.clone() + "abc" + &String::from("d"); println!("{t}"); let mut u = t.clone(); u += "x"; u += &t; println!("{}", u.len()); u.truncate(5); println!("{u}"); u.clear(); println!("{:?} {}", u, u.is_empty());
    println!("{}", vec!["a", "b", "c"].join(", ")); println!("{}", ["x".to_string(), "y".to_string()].concat()); println!("{}", "ab".repeat(3)); println!("{:?}", words("  one two   three "));
    println!("{} {}", cow("a b c"), cow("abc")); let c: Cow<str> = "z".into(); println!("{:?} {}", c, c.clone().into_owned() + "y");
    let p = P { name: "n".into(), tags: vec!["a".into(), String::new()], o: Some("q".into()) }; println!("{p:?}\n{p:#?} {}", p == p.clone()); println!("{:?}", P::default());
    let mut w = String::new(); write!(w, "{}-{:03}", 1, 7).unwrap(); writeln!(w, "!").unwrap(); print!("{w}"); println!("{}", format!("{:?}{}", 'a', 1.5));
    println!("{:?} {:?}", "12".parse::<i32>(), "x".parse::<i32>().map_err(|e| e.to_string())); println!("{:?}", String::from_utf8(vec![104, 105])); println!("{:?}", String::from_utf8(vec![255]).map_err(|e| e.to_string())); println!("{}", String::from_utf8_lossy(&[104, 255, 105]));
    let v: Vec<String> = "a,b,,c".split(',').map(|x| x.to_owned()).collect(); println!("{v:?}"); let j: String = v.iter().map(|x| x.as_str()).collect(); println!("{j}"); let r: String = "abc".chars().rev().collect(); println!("{r}");
    let mut d = String::from("hello"); println!("{:?}", d.drain(1..3).collect::<String>()); println!("{d}"); d.retain(|c| c != 'l'); println!("{d}"); d.replace_range(0..1, "J"); println!("{d} {:?}", d.split_off(1));
    println!("{:?}", "a=b=c".split_once('=')); println!("{:?}", "line1\nline2\r\n\nx".lines().collect::<Vec<_>>()); println!("{:?}", "abcabc".rsplitn(2, 'b').collect::<Vec<_>>()); println!("{:?}", " x ".trim()); println!("{:?}", "xxabxx".trim_matches('x')); println!("{:?}", "abc".bytes().map(|b| b + 1).collect::<Vec<u8>>());
    let b: Box<str> = d.clone().into_boxed_str(); println!("{b} {}", b.len()); let e: Box<[u8]> = "abc".as_bytes().into(); println!("{e:?}"); let z: String = b.into(); println!("{z}"); let mut q: Vec<String> = ["b", "a", "c"].iter().map(|s| s.to_string()).collect(); q.sort(); println!("{q:?} {}", q.contains(&"a".to_string())); println!("{:?}", q.iter().max());
    let r: Result<(), TryReserveError> = String::new().try_reserve(10); println!("{r:?}"); println!("{}", 'a'.to_string() + &5.to_string() + &true.to_string() + &1.5f32.to_string()); match s.as_str() { ">>" => println!("no"), _ => println!("yes") } println!("{}", "a" == String::from("a")); println!("{:?}", "ß".to_uppercase()); println!("{:?}", "tEST".chars().flat_map(char::to_uppercase).collect::<String>());
}
