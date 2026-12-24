// Where a macro and its arguments wrote together what is wrong, the place is in the macro.
macro_rules! make {
    ($n:ident) => {
        struct $n; //~ ERROR
    };
}
make!(A);
make!(A);
fn main() {}
