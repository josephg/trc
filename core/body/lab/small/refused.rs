// The functions of `told.rs` that rustc's borrow checker refuses, though their types are right.

fn move_then_copy_field(p: P) {
    with_p(p, p.n)
}

fn mut_then_copy(mut x: i32) {
    number_last(&mut x, x)
}

fn explicit_mut_arg(mut v: Vec<usize>) {
    both(&mut v, v.len())
}

fn unit_struct_moved_twice() {
    let a = S;
    let b = a;
    let c = a;
}

fn false_edge(y: &mut (bool, bool)) {
    let r = &mut y.1;
    match y {
        (false, true) => {}
        (true, _) => *r = false,
        (false, _) => {}
    }
}

fn const_condition() {
    let mut x = 1;
    let r = &mut x;
    if false {
        x = 2;
    }
    eat(r);
}

fn while_true() -> i32 {
    let x;
    while true {
        x = 1;
        break;
    }
    x
}

fn unique_capture(x: &mut i32) {
    let c = || *x = 1;
    let r = &x;
    eat(c);
    eat(r);
}

fn scope_end_no_drop() {
    let r;
    {
        let x = 1;
        r = &x;
    }
    eat(r);
}

fn temp_end_no_drop() {
    let r = id(&id(1));
    eat(r);
}

fn let_wild_of_place(x: String) {
    let r = &x;
    drop(x);
    let _ = r;
}

fn match_wildcard_only(x: String) {
    let r = &x;
    drop(x);
    match r {
        _ => {}
    }
}

fn statement_reads_place() {
    let mut x = 1;
    let r = &mut x;
    x;
    eat(r);
}

fn written_type<'a>(x: &'a u8) {
    let _: Option<&'static u8> = Some(x);
}

fn cast<'a>(x: &'a u8) {
    let y = x as *const u8;
    let z = x as &'static u8;
}

fn turbofish<'a>(x: &'a u8) {
    for_static::<&'a u8>();
}
