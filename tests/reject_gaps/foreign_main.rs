// Declared, not defined.
extern "C" {
    fn other();
    fn main(); //~ ERROR
}
