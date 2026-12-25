#![deny(dead_code)]
// Two structs have a field of the same name: that of one is read, that of the other is not.
struct Read { x: u8 }
struct Unread { x: u8 } //~ ERROR
struct Placed { a: u8, b: u8 } //~ ERROR
union Both {
    whole: u32,
    part: u8, //~ ERROR
}
trait Asked { fn ask(&self); }
#[allow(dead_code)]
struct Idle;
impl Asked for Idle {
    fn ask(&self) { only_from_idle(); }
}
fn only_from_idle() {} //~ ERROR
struct Asks;
impl Asked for Asks {
    fn ask(&self) {}
}

fn main() {
    let _ = Read { x: 1 }.x;
    let _ = Unread { x: 1 };
    let _ = std::mem::offset_of!(Placed, a);
    let both = Both { whole: 1 };
    let _ = unsafe { both.whole };
    Asks.ask();
    all();
}

mod more {
    // Read through a pointer, by `.0.0`, and not at all.
    struct Points { to: *mut u8 }
    struct Inner(u8);
    struct Outer(Inner);
    struct Lost { to: u8 } //~ ERROR
    struct Written { at: u8 }
    // What the value of a variant names is none.
    enum Values { First = i8::MIN as isize, Second = Values::First as isize + 1 }
    pub fn all() {
        let p = Points { to: &mut 1 };
        unsafe { *p.to = 2; }
        let _ = Lost { to: 1 };
        // To write to a field counts as a use, as in rustc.
        let mut written = Written { at: 1 };
        written.at = 2;
        println!("{} {}", Outer(Inner(1)).0.0, Values::Second as isize);
    }
}
fn all() { more::all(); }
