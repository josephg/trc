// What a guard may do: change what no arm looks at, also in the matched value, and read all of it.
struct Reader { kind: u8, seen: Vec<u8> }
impl Reader {
    fn peek(&self) -> Option<u8> { self.seen.last().copied() }
    fn next(&mut self) -> bool { self.seen.pop().is_some() }
    fn step(&mut self) -> u8 {
        match self.peek() {
            Some(1) if self.next() => 1,
            Some(c) if { self.seen.push(c); c > 2 } => c,
            _ => 0,
        }
    }
    fn by_kind(&mut self) -> usize {
        match self.kind {
            1 if { self.seen.push(7); false } => 0,
            1 if self.seen.len() > 1 => self.seen.len(),
            _ => 99,
        }
    }
}
fn main() {
    let mut r = Reader { kind: 1, seen: vec![3, 1] };
    let (a, b) = (r.step(), r.step());
    println!("{a} {b} {} {:?}", r.by_kind(), r.seen);
    let mut x = (Some(1), vec![5]);
    match x {
        (Some(1), ref mut v) if { x.0.is_some() } => v.push(6),
        _ => {}
    }
    match x.0 {
        Some(_) if { x.1.push(8); x.1.len() > 9 } => println!("long"),
        Some(n) => println!("{n} {:?}", x.1),
        None => {}
    }
    let mut b = Box::new(1);
    for i in 0..3 {
        let r = &mut *b;
        *r += i;
        b = Box::new(*r * 2);
    }
    println!("{b}");
}
