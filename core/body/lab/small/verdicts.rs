// Functions that rustc takes or refuses: `//~ E0282` stands in each line where it has this error, and `make.sh` asks
// whether that is so. `verdicts.rs` in `src/` compares the reader with it.

// The way of a receiver ends at a type that is not known yet, though `P` has the method itself.
fn end_of_the_way() {
    let x = P::new(any()); //~ E0282
    let y = x.clone();
    let z: P<u8> = y;
}
fn the_way_is_known() {
    let x = P::new(1u8);
    let y = x.clone();
    let z: P<u8> = y;
}
