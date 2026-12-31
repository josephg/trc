// What was moved on one way, as by `drop(guard)`, keeps nothing alive there.
#![allow(warnings)]
mod drop_closure {
    use std::{cell::{Ref, RefCell, RefMut}, sync::Arc};
    pub struct Span<'a> { x: &'a RefCell<u32> } impl<'a> Span<'a> { fn ext(&self) -> RefMut<'_, u32> { self.x.borrow_mut() } } impl Drop for Span<'_> { fn drop(&mut self) {} }
    pub fn bevy(reg: &Arc<std::sync::RwLock<Vec<u32>>>, q: &mut Vec<Box<dyn FnOnce()>>) { let app = reg.clone(); let r = app.read().unwrap(); let Some(v) = r.get(0) else { return }; if *v == 1 { drop(r); return; } if let Some(w) = r.get(1) { let w = w.clone(); drop(r); q.push(Box::new(move || { app.read(); drop(w); })); } }
}
mod drop_state {
    use std::cell::RefCell; pub struct T; impl T { fn adv(&mut self, d: u8) -> Result<Option<u32>, String> { Ok(None) } } pub struct S { t: Option<RefCell<T>>, cb: Box<dyn FnMut(u32)> }
    impl S { pub fn put(&mut self, d: u8) { if let Some(t) = &self.t { let mut p = t.borrow_mut(); match p.adv(d) { Ok(o) => { if let Some(e) = o { (self.cb)(e); } } Err(_) => { drop(p); self.t = None; } } } } }
    pub struct Q<'a> { r: &'a mut Vec<u32> } impl Drop for Q<'_> { fn drop(&mut self) {} } impl Q<'_> { fn cap(&self) -> usize { 1 } } pub struct U { v: Vec<u32> } impl U { fn sub(&mut self) -> Q<'_> { Q { r: &mut self.v } } fn submit(&mut self) -> Result<(), String> { Ok(()) } }
    pub fn flush(i: &mut U, n: usize) -> Result<(), String> { let q = i.sub(); debug_assert!(q.cap() >= n); if q.cap() + n > 3 { drop(q); i.submit()?; } Ok(()) }
}
mod drop_match {
    use std::sync::{Arc, RwLock, atomic::{AtomicBool, Ordering}}; pub enum L { Loading, Done(u32) } pub struct St { l: L, w: Vec<u32> } pub struct P { state: RwLock<St> }
    pub fn join(shared: Arc<P>, t: Option<u32>, n: &AtomicBool) -> Option<Arc<P>> {
        let mut state = shared.state.write().unwrap();
        match state.l {
            L::Loading if n.load(Ordering::Acquire) => { drop(state); Some(shared) }
            L::Loading => { if t.is_some() { let i = state.w.iter().position(|w| *w == 1); if let Some(i) = i { state.w.remove(i); } } None }
            L::Done(_) => { drop(state); Some(shared) }
        }
    }
}
mod redb {
    pub struct G<'a>(&'a [u8]); impl Drop for G<'_> { fn drop(&mut self) {} } impl G<'_> { fn v(&self) -> Pages<'_> { Pages(self.0) } } pub struct Pages<'a>(&'a [u8]); impl Pages<'_> { fn pages(&self) -> Result<Vec<u32>, String> { Ok(vec![]) } }
    pub struct T; impl T { fn get(&self, k: &u32) -> Result<Option<G<'_>>, String> { Ok(None) } fn remove(&mut self, k: &u32) -> Result<Option<G<'_>>, String> { Ok(None) } }
    pub fn f(t: &mut T) -> Result<(), String> { loop { let Some(e) = t.get(&1)? else { break; }; let p = e.v().pages()?; let n = p.len(); let mut new = vec![]; for q in p { if q > 1 { new.push(q) } } if new.len() != n { drop(e); if new.is_empty() { t.remove(&1)?; } else { t.remove(&2)?; } } else { break } } Ok(()) }
}
mod way_s1 {
    pub struct Q<'a> { r: &'a mut u32 } impl Drop for Q<'_> { fn drop(&mut self) {} } fn sub(v: &mut u32) -> Q<'_> { Q { r: v } } fn submit(v: &mut u32) {}
    pub fn plain(i: &mut u32, n: bool) { let q = sub(i); if n { drop(q); submit(i); } }
}
mod way_s2 {
    pub struct Q<'a> { r: &'a mut u32 } impl Drop for Q<'_> { fn drop(&mut self) {} } fn sub(v: &mut u32) -> Q<'_> { Q { r: v } } fn submit(v: &mut u32) -> Result<(), u32> { Ok(()) }
    pub fn asks(i: &mut u32, n: bool) -> Result<(), u32> { let q = sub(i); if n { drop(q); submit(i)?; } Ok(()) }
}
mod way_s3 {
    pub struct Q<'a> { r: &'a mut u32 } impl Drop for Q<'_> { fn drop(&mut self) {} } fn sub(v: &mut u32) -> Q<'_> { Q { r: v } } fn submit(v: &mut u32) {} fn new() -> bool { true }
    pub fn around(i: &mut u32, n: bool) { let mut q = sub(i); loop { if new() { drop(q); submit(i); q = sub(i); } if new() { break } } }
    pub fn twice(i: &mut u32, n: bool) { let q = sub(i); if new() { drop(q); if new() { submit(i); } else { while new() { submit(i) } } submit(i); } }
    pub fn arms(i: &mut u32, n: u8) { let q = sub(i); match n { 0 => drop(q), 1 => { drop(q); submit(i) } 2 => { let p = q; drop(p); submit(i) } _ => {} } }
    pub fn right(n: u8) { let mut x = 1; let q = sub(&mut x); match n { 0 => drop(q), 1 => { drop(q); x = 2 } _ => {} } }
}
fn main() {}
