use lab::*; trait Put<T> { fn put(&mut self, t: T); fn twice(&mut self, t: T) where T: Copy { self.put(t); self.put(t) } } impl Put<u8> for Vec<u8> { fn put(&mut self, t: u8) { self.push(t) } } impl Put<char> for String { fn put(&mut self, t: char) { self.push(t) } }
fn all<P: Put<T>, T: Copy>(p: &mut P, t: T) { p.put(t); p.twice(t); }
fn main() { let mut v = Vec::new(); all(&mut v, 3); show!(v); let mut s = String::new(); all(&mut s, 'x'); show!(s); }
