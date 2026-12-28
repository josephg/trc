// Functions that rustc takes or refuses: `//~ E0282` stands in each line where it has this error, and `make.sh` asks
// whether that is so. `verdicts.rs` in `src/` compares the reader with it. `//> E0282` stands where the reader has the
// error of the line marked `//~` in the same function, as long as finding rustc's place is work of the messages (step 8
// of `designs/CORE.md`).

// The way of a receiver ends at a type that is not known yet, though `P` has the method itself.
fn end_of_the_way() {
    let x = P::new(any()); //~ E0282
    let y = x.clone(); //> E0282
    let z: P<u8> = y;
}
fn the_way_is_known() {
    let x = P::new(1u8);
    let y = x.clone();
    let z: P<u8> = y;
}
