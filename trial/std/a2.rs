struct Loud(u32);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0); } }
fn grid(n: usize) -> Vec<Vec<u32>> { (0..n).map(|y| (0..n).map(|x| (x * y) as u32 % 7).collect()).collect() }
fn parse(s: &str) -> Result<Vec<u32>, String> {
    let mut l = Vec::new(); let mut n = None;
    for b in s.as_bytes().iter() { let b = *b; if b == b',' { l.push(n.take().ok_or(format!("empty at {}", l.len()))?); } else if b >= b'0' && b <= b'9' { n = Some(n.unwrap_or(0) * 10 + (b - b'0') as u32); } else { return Err(format!("bad {:?}", b as char)); } }
    if let Some(n) = n { l.push(n); } Ok(l)
}
fn keep<F: Fn(&Loud) -> bool>(l: Vec<Loud>, f: F) -> Vec<Loud> { let mut out = Vec::new(); for x in l { if f(&x) { out.push(x) } } out }
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C, a: A) -> C { g(f(a)) }
fn sort(l: &mut Vec<u32>) { let n = l.len(); for i in 0..n { let mut j = i; while j > 0 && l[j - 1] > l[j] { l.swap(j - 1, j); j -= 1; } } }
fn main() {
    let g = grid(4); println!("{:?}", g);
    println!("{:?} {:?} {:?}", parse("1,22,333"), parse("1,,2"), parse("1,x"));
    let big = 2; let l = keep(vec![Loud(1), Loud(2), Loud(3), Loud(4)], |x| x.0 % 2 == big % 2);
    println!("kept {}", l.len());
    let m = l.iter().map(|x| x.0).collect::<Vec<_>>(); println!("{:?}", m); drop(l);
    let mut calls = 0; let mut count = |n: u32| { calls += n; calls }; count(3); count(4); println!("calls {}", calls);
    let name = String::from("ab"); let add = move |s: &str| { let mut t = name.clone(); t.push_str(s); t }; println!("{} {}", add("c"), add("d"));
    println!("{}", compose(|x: u32| x + 1, |y| format!("{}!", y), 41));
    let mut v = vec![5, 3, 9, 1, 3]; sort(&mut v); println!("{:?} {:?} {:?}", v, v.first(), v.last());
    let o = Some(Loud(9)); let n = o.map(|x| { println!("in {}", x.0); x.0 + 1 }); println!("{:?}", n);
    let mut st: Vec<Box<Loud>> = Vec::new(); st.push(Box::new(Loud(20))); st.push(Box::new(Loud(21))); let top = st.pop().unwrap(); println!("top {} {}", top.0, st.len());
}
