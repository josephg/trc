struct Rng { s: u64 }
impl Rng { fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s } }
enum Op { Add(u64), Mul(u64), Xor(u64, u64), Neg, Skip }
fn op(r: &mut Rng) -> Op { let a = r.next(); match a % 5 { 0 => Op::Add(a >> 7), 1 => Op::Mul(a >> 9 | 1), 2 => Op::Xor(a, a >> 3), 3 => Op::Neg, _ => Op::Skip } }
fn eval(l: &Vec<Op>, x: u64) -> u64 { let mut x = x; for o in l.iter() { x = match o { Op::Add(n) => x.wrapping_add(*n), Op::Mul(n) => x.wrapping_mul(*n), Op::Xor(a, b) => x ^ *a ^ *b, Op::Neg => !x, Op::Skip => x }; } x }
fn sums(l: &Vec<u64>) -> u64 { l.iter().map(|x| *x % 1000).filter(|x| x % 3 != 0).fold(0u64, |a, b| a + b) }
fn sort(l: &mut Vec<u64>) { let n = l.len(); let mut gap = n / 2; while gap > 0 { let mut i = gap; while i < n { let mut j = i; while j >= gap && l[j - gap] > l[j] { l.swap(j - gap, j); j -= gap; } i += 1; } gap /= 2; } }
struct Node { key: u64, left: Option<Box<Node>>, right: Option<Box<Node>> }
fn insert(t: Option<Box<Node>>, key: u64) -> Option<Box<Node>> { match t { None => Some(Box::new(Node { key, left: None, right: None })), Some(b) => { let mut n = *b; if key < n.key { n.left = insert(n.left, key); } else { n.right = insert(n.right, key); } Some(Box::new(n)) } } }
fn depth(t: &Option<Box<Node>>) -> u32 { match t { None => 0, Some(n) => { let a = depth(&n.left); let b = depth(&n.right); 1 + if a > b { a } else { b } } } }
fn text(n: u64) -> usize { let mut t = 0; for i in 0..n { let s = format!("{}-{}", i, i * 7); let mut u = String::from("x"); u.push_str(s.as_str()); t += u.len(); } t }
fn all(k: u64) -> u64 {
    let mut r = Rng { s: 88172645463325252 }; let ops: Vec<Op> = (0..1000).map(|_| op(&mut r)).collect(); let mut x = 1; for _ in 0..20 * k { x = eval(&ops, x); }
    let mut l: Vec<u64> = (0..20000).map(|_| r.next() >> 20).collect(); let mut s = 0; for _ in 0..50 * k { s += sums(&l); } sort(&mut l);
    let mut t = None; for _ in 0..200 * k { t = insert(t, r.next()); }
    x ^ s ^ l[777] ^ depth(&t) as u64 ^ text(500 * k) as u64
}
fn main() { let k = std::env::args().nth(1).map_or(1, |x| x.parse().unwrap()); println!("{}", all(k)); }
