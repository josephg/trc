macro_rules! m {
    ($($a:ident),*) => {
        [$(1),*] //~ ERROR attempted to repeat an expression containing no syntax variables
    };
}
fn main() { let _ = m![x]; }
