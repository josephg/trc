// What a guard borrows of a binding is in the way when that is moved after it; `let _ = r;` needs `r`; and to rustc any
// arm may follow the tests of the one before.
enum E {
    A(i32, i32),
    B,
}
fn after_guard(x: Option<Option<String>>) {
    match x {
        Some(y) if let Some(ref z) = y => { //~ ERROR because it is borrowed
            println!("{z}");
            drop(y);
        }
        _ => {}
    }
}
fn unused(x: &mut E) {
    let r = &mut *x;
    match x { //~ ERROR cannot use `*x` because it was mutably borrowed
        E::A(..) => {}
        E::B => {}
    }
    let _ = r;
}
fn next_arm(y: &mut (bool, bool)) {
    let r = &mut y.1;
    match y { //~ ERROR cannot use `y.1` because it was mutably borrowed
        (false, true) => {}
        (true, _) => *r = false,
        (false, _) => {}
    }
}
fn first_arm(y: &mut (bool, bool)) {
    let r = &mut y.1;
    match y {
        (true, _) => *r = false,
        (false, true) => {}
        (false, _) => {}
    }
}
fn guards(x: Option<Option<String>>, n: Option<Option<i32>>) -> usize {
    let m = match n {
        Some(y) if let Some(ref z) = y => *z + y.unwrap(),
        _ => 0,
    };
    m as usize
        + match x {
            Some(mut y) if let Some(ref z) = y && !z.is_empty() => {
                y.take();
                y.map_or(1, |s| s.len())
            }
            Some(y) if y.is_none() => 2,
            Some(y) => y.unwrap().len(),
            None => 3,
        }
}
fn type_known_later() -> usize {
    match Some(vec![]) {
        Some(mut v) if let 0 = v.len() => {
            v.push(1);
            v.len()
        }
        _ => 5,
    }
}
fn main() {
    println!("{}", type_known_later());
    after_guard(Some(None));
    unused(&mut E::A(1, 2));
    next_arm(&mut (true, true));
    first_arm(&mut (true, true));
    println!("{}", guards(Some(Some("ab".into())), Some(Some(3))));
}
