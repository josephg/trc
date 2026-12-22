// E0428: two variants of one name, both on
enum E {
    #[cfg(all())] A,
    #[cfg(not(off))] A, //~
}
fn main() {}
