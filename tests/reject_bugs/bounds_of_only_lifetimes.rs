// What a type asks that has no parameters but lifetimes is asked where the type is used, too.
trait Tr {}
struct Rec<'a>(&'a u8)
where
    &'a u8: Tr;
struct Field<'a>(Rec<'a>); //~ ERROR
struct Forever(Rec<'static>); //~ ERROR
fn taken(_: Rec) {} //~ ERROR
struct Known<'a>(Rec<'a>)
where
    &'a u8: Tr;

fn in_a_body(x: &u8) {
    let _: Option<Rec> = None; //~ ERROR
    let _ = size_of::<Rec>(); //~ ERROR
    let _: fn(Rec<'static>) = |_| (); //~ ERROR
}
fn made(x: &u8) {
    Rec(x); //~ ERROR
}

fn main() {}
