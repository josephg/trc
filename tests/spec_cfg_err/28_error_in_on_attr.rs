// E0425: a mistake in a statement that is on
fn main() {
    #[cfg(off)] nope();
    #[cfg(not(off))] nope(); //~
}
