// E0505
// `let _ = r` reads nothing, but what is in `r` must still be good.
fn main() {}
fn moved(x: String) { let r = &x; drop(x); let _ = r; } //~ ERROR
fn part(x: String) { let r = (&x, 1); drop(x); let _ = r.0; } //~ ERROR
fn changed(x: &mut u8) { let r = &mut *x; *x = 1; let _ = *r; } //~ ERROR
fn whole(x: String) { let r = (&x, 1); drop(x); let (_, b) = r; let _ = b; } //~ ERROR
fn matched(x: String) { let r = &x; drop(x); match r { _ => {} } } //~ ERROR
fn lent(x: &mut u8, mut y: String) { let r = &mut *x; let _ = x; let _ = *x; *r = 1; let r = &mut y; let _ = y; match y { _ => {} } r.clear(); }
fn fine(x: String) { let r = (&x, 1); let b = r.1; drop(x); let _ = b; }
