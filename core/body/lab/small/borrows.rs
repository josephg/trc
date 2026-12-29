// Functions whose values rustc finds to be there or gone, and to be changed where they may or not: `//~ E0382` stands in
// each line where it has this error, and `make.sh` asks whether that is so. `verdicts.rs` in `src/` compares what
// `derust-borrows` says. In the scope of `names::all`, where functions have no parameters and no closures: for those see
// `core/borrows/ui.py`.

// ---- gone: E0382

fn moved_twice() {
    let a = Text::new();
    let b = a;
    let c = a; //~ E0382
}
fn moved_and_lent() {
    let a = Text::new();
    let b = a;
    a.len(); //~ E0382
}
fn a_copy_stays() {
    let a = 1u8;
    let b = a;
    let c = a;
    let h: Held<u8> = any();
    let i = h;
    let j = h;
}
fn on_one_way_only() {
    let a = Text::new();
    if any() {
        let b = a;
    }
    let c = a; //~ E0382
}
fn on_ways_that_do_not_meet() {
    let a = Text::new();
    if any() {
        let b = a;
    } else {
        let c = a;
    }
}
fn a_way_that_ends() {
    let a = Text::new();
    if any() {
        let b = a;
        return;
    }
    let c = a;
}
fn in_a_loop() {
    let a = Text::new();
    loop {
        let b = a; //~ E0382
    }
}
fn made_anew_in_a_loop() {
    loop {
        let a = Text::new();
        let b = a;
    }
}
fn set_again_in_a_loop() {
    let mut a = Text::new();
    loop {
        let b = a;
        a = Text::new();
    }
}
fn left_after_the_move() {
    let a = Text::new();
    loop {
        let b = a;
        break;
    }
}
fn a_part_and_the_whole() {
    let a = (Text::new(), Text::new());
    let b = a.0;
    let c = a.1;
    let d = a; //~ E0382
}
fn the_whole_and_a_part() {
    let a = (Text::new(), 1u8);
    let b = a;
    let c = a.1; //~ E0382
}
fn the_other_part() {
    let a = (Text::new(), Text::new());
    let b = a.0;
    a.1.len();
    a.0.len(); //~ E0382
}
fn a_part_is_set_again() {
    let mut a = (Text::new(), Text::new());
    let b = a.0;
    a.0 = Text::new();
    let c = a;
}
fn a_part_of_what_is_gone() {
    let mut a = (Text::new(), Text::new());
    let b = a;
    a.0 = Text::new(); //~ E0382
}
fn out_of_a_pattern() {
    let a = (Text::new(), Text::new());
    match a {
        (b, _) => {}
    }
    a.1.len();
    match a {
        (b, _) => {} //~ E0382
    }
}
fn looked_at_when_gone() {
    let a = Text::new();
    let b = a;
    let _ = a;
}
fn a_guard_that_fails() {
    let a = (Text::new(), 1u8);
    match a {
        (b, 1) if any() => {}
        (b, _) => {}
    }
}
fn elements() {
    let a = [Text::new(), Text::new(), Text::new()];
    let [b, _, _] = a;
    let [_, .., c] = a;
    let [_, d, _] = a;
    let [e, ..] = a; //~ E0382
}
fn copied_out_before_the_whole() {
    let a = (1u8, Text::new());
    let b @ (c, _) = a;
}
fn fields_of_a_union_go_together() {
    let two = Two32 { a: 1 };
    let same = two;
    let n = unsafe { two.b }; //~ E0382
}

// ---- never set: E0381

fn never_set() {
    let a: u8;
    let b = a; //~ E0381
}
fn set_on_one_way() {
    let a: u8;
    if any() {
        a = 1;
    }
    let b = a; //~ E0381
}
fn set_on_all_ways() {
    let a: u8;
    if any() {
        a = 1;
    } else {
        a = 2;
    }
    let b = a;
}
fn set_or_gone() {
    let a: u8;
    match any::<bool>() {
        true => a = 1,
        false => return,
    }
    let b = a;
}
fn set_in_a_loop_that_may_not_run() {
    let a: u8;
    while true {
        a = 1;
        break;
    }
    let b = a; //~ E0381
}
fn set_in_a_loop() {
    let a: u8;
    loop {
        a = 1;
        break;
    }
    let b = a;
}
fn set_before_the_next_condition() {
    let a: u8;
    if any() && {
        a = 1;
        true
    } && a == 1
    {}
}
fn a_part_of_nothing() {
    let mut a: (u8, u8);
    a.0 = 1; //~ E0381
}
fn a_field_of_a_union_is_all() {
    let mut two: Two32;
    two.a = 1; //~ E0381
}
fn behind_what_never_returns() {
    let a: u8;
    if any() {
        a = 1;
    } else {
        any::<!>();
    }
    let b = a;
}

// ---- set twice: E0384

fn set_twice() {
    let a = 1u8;
    a = 2; //~ E0384
}
fn set_twice_and_late() {
    let a;
    a = 1u8;
    a = 2; //~ E0384
}
fn set_in_each_round() {
    let a;
    loop {
        a = 1u8; //~ E0384
    }
}
fn another_one_in_each_round() {
    loop {
        let a;
        a = 1u8;
    }
}
fn left_early_in_a_round() {
    loop {
        let a;
        if any() {
            a = 1u8;
            continue;
        }
        a = 2u8;
    }
}
fn bound_again_when_a_guard_fails() {
    match any::<(u8, u8)>() {
        (a, 1) | (1, a) if a == 2 => {}
        _ => {}
    }
}
fn bound_by_two_ways() {
    match any::<(bool, u8, u8)>() {
        (true, a, _) | (false, _, a) if a == 1 => {}
        _ => {}
    }
}

// ---- moved out of what must stay whole: E0507, E0508

fn behind_a_reference() {
    let p: &Text = any();
    let a = *p; //~ E0507
}
fn behind_a_mutable_one() {
    let p: &mut (Text, u8) = any();
    let a = p.1;
    let b = p.0; //~ E0507
}
fn behind_a_raw_one() {
    let p: *const Text = any();
    let a = unsafe { *p }; //~ E0507
}
fn behind_a_call_of_deref() {
    let p = P::new(Text::new());
    let a = *p; //~ E0507
}
fn by_a_pattern() {
    let p: &(Text, Text) = any();
    match *p { //~ E0507
        (a, b) => {}
    }
}
fn by_a_pattern_that_lends() {
    let p: &(Text, Text) = any();
    match *p {
        (ref a, _) => {}
    }
    let (a, b) = p;
}
fn out_of_a_slice() {
    let p: &[Text] = any();
    let a = p[0]; //~ E0508
}
fn out_of_an_array() {
    let a = [Text::new()];
    let b = a[0]; //~ E0508
}
fn a_mutable_reference_is_lent_on() {
    let p: &mut Text = any();
    let q: &mut Text = p;
    p.len();
}

// ---- changed without `mut`: E0594, E0596

fn a_part_without_mut() {
    let a = (1u8, 2u8);
    a.0 = 2; //~ E0594
}
fn lent_without_mut() {
    let a = 1u8;
    let b = &mut a; //~ E0596
}
fn lent_twice_without_mut() {
    let a = 1u8; //~ E0596
    let b = &mut a;
    let c = &mut a;
}
fn with_mut() {
    let mut a = (1u8, 2u8);
    a.0 = 2;
    let b = &mut a;
}
fn through_a_mutable_reference() {
    let p: &mut u8 = any();
    *p = 1;
}
fn through_a_shared_one() {
    let p: &(u8, u8) = any();
    p.0 = 1; //~ E0594
}
fn through_a_raw_one() {
    let p: *mut u8 = any();
    let q: *const u8 = any();
    unsafe { *p = 1 };
    unsafe { *q = 1 }; //~ E0594
}
fn a_shared_one_to_a_mutable_one() {
    let p: &&mut u8 = any();
    **p = 1; //~ E0594
}
fn a_mutable_one_within_a_variable() {
    let a: (&mut u8, u8) = any();
    *a.0 = 1;
}
