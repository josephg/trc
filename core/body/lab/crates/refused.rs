// Functions in the scope of `names::all` in `src/lib.rs`, for `verdicts`.

// Core has the name, but only for crates that name its feature.
fn constant() {
    let d: Duration = Duration::MILLISECOND; //~ E0658
}
fn method() {
    let n: u16 = 5u8.widen(); //~ E0658
}
fn path() {
    let f: fn(u8) -> u16 = u8::widen; //~ E0658
}
fn stable() {
    let d: Duration = Duration::ZERO;
}

fn not_all_of_u128() {
    let m: u128 = 5;
    match m { //~ E0004
        0..=0xFFFF_FFFF_FFFF_FFFF_FFFF => {}
        0x1_0000_0000_0000_0000_0001.. => {}
    }
}
fn not_the_last_of_u128() {
    let m: u128 = 5;
    match m { //~ E0004
        0..0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF => {}
    }
}
