// Within the value of a `let` it keeps what stands where a part of it is made; not what is assigned there, what a
// `break` gives, what is repeated, and not the parts of something of which only one is taken.
struct N(i32);
struct Field<T> {
    a: T,
}
fn made() -> N {
    N(1)
}
fn assigned() -> i32 {
    let r;
    let _z = {
        r = &made(); //~ ERROR temporary value dropped while borrowed
        1
    };
    r.0
}
fn assigned_in_arm() -> i32 {
    let r;
    let _z = match 1 {
        _ => r = [&made()], //~ ERROR temporary value dropped while borrowed
    };
    r[0].0
}
fn by_break() -> i32 {
    let r = 'a: {
        if true {
            break 'a (&made(), 1); //~ ERROR temporary value dropped while borrowed
        }
        (&made(), 2)
    };
    r.0.0
}
fn repeated() -> i32 {
    let r = [&made(); 2]; //~ ERROR temporary value dropped while borrowed
    r[0].0
}
fn element() -> i32 {
    let r = [&made()][0]; //~ ERROR temporary value dropped while borrowed
    r.0
}
fn field() -> i32 {
    let r = &Field { a: &made() }.a; //~ ERROR temporary value dropped while borrowed
    r.0
}
fn operand_of_struct() -> i32 {
    let r = std::hint::black_box(1) + Field { a: &made() }.a.0;
    r
}
fn main() {
    // These are kept.
    let a = { if 1 < 2 {} &made() };
    let b = &(&made()).0;
    let c = match 1 { x if x > 0 => &made(), -1 | -2 => &N(2), _ => &N(3) };
    let d = Field::<&N> { a: &made() };
    let e = Some::<Field<&N>>(Field { a: &made() });
    let f = { { 1; } *&&made() }.0;
    println!("{} {} {} {} {} {f}", a.0, b, c.0, d.a.0, e.unwrap().a.0);
    println!("{} {} {}", assigned(), assigned_in_arm(), by_break());
    println!("{} {} {} {}", repeated(), element(), field(), operand_of_struct());
}
