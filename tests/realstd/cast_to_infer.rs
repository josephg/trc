// `x as _` behind a `&`, where only what follows tells the type.
struct M<T> { v: Vec<T> } impl<T> M<T> { fn new() -> Self { M { v: vec![] } } fn ins(&mut self, t: T) -> Option<usize> { self.v.push(t); Some(self.v.len() - 1) } fn get(&self, i: usize) -> Option<&T> { self.v.get(i) } }
struct Sl<'a, T>(&'a mut [Option<T>]);
impl<'a, T> Sl<'a, T> { fn ins(&mut self, t: T) -> Option<usize> { let i = self.0.iter().position(|x| x.is_none())?; self.0[i] = Some(t); Some(i) } fn get(&self, i: usize) -> Option<&T> { self.0.get(i)?.as_ref() } }
fn main() {
    let mut m = M::new(); let a = m.ins(42).unwrap(); let b = m.ins('K' as _).unwrap();
    assert_eq!(m.get(a).cloned(), Some(42)); assert_eq!(m.get(b).cloned(), Some('K' as _)); println!("{:?}", m.v);
    const DEF: Option<()> = None; let _ = DEF;
    let mut e = [None, None, None]; let mut m = Sl(&mut e[..]); let b = m.ins(42).unwrap(); let k = m.ins('K' as _).unwrap(); assert_eq!(m.get(b).cloned(), Some(42)); assert_eq!(m.get(k).cloned(), Some('K' as _)); println!("{:?}", m.0);
}
