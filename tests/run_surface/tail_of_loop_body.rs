// The values that the last expression of the body of a `for` lends to end before what its pattern binds.
use std::sync::{Arc, Mutex, MutexGuard};

struct Loud(u32);
impl Drop for Loud {
    fn drop(&mut self) { println!("gone {}", self.0); }
}
type Slot = Arc<Mutex<Option<Loud>>>;
fn held(l: &Slot) -> MutexGuard<'_, Option<Loud>> { l.lock().unwrap() }

struct Seen<'a>(&'a Loud);
impl Drop for Seen<'_> {
    fn drop(&mut self) { println!("seen {}", self.0.0); }
}
impl Seen<'_> {
    fn one(&self) -> bool { self.0.0 == 1 }
}

fn main() {
    let l: Vec<(u32, Slot)> = (0..3).map(|i| (i, Arc::new(Mutex::new(Some(Loud(i)))))).collect();
    for k in l { if let Some(x) = held(&k.1).take() { println!("took {}", x.0); } }
    for k in [Loud(1), Loud(2)] { match Seen(&k).one() { true => println!("one"), _ => println!("other") } }
    for k in [Loud(3), Loud(4)] {
        if k.0 == 3 { continue; }
        if Seen(&k).one() { println!("no"); } else { println!("yes"); }
    }
}
