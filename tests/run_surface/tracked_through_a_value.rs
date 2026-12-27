// The place that a fn with `#[track_caller]` sees when it is called through a variable, a field or a block.
use std::panic::Location;
type L = &'static Location<'static>;
#[track_caller] fn own() -> L { Location::caller() }
#[track_caller] fn one(_: u8) -> L { Location::caller() }
struct Holder<F> { f: F }
fn show(n: &str, l: L) { println!("{n}: {}:{}", l.line(), l.column()); }
fn main() {
    let f = own;
    let g = one;
    let h = Holder { f: own };
    let l = [own];
    let r = &own;
    show("local", f());
    show("one", g(1));
    show("parens", (f)());
    show("field", (h.f)());
    show("index", l[0]());
    show("by ref", (*r)());
    show("ref", r());
    show("block", { own }());
    show("path", own());
    show("path in parens", (own)());
    let x = f(); show("alone", x);
    let y = 1 + f().line(); println!("{y}");
    show("second line",
        f());
}
// prints places
