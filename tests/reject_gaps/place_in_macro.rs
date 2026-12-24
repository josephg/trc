// Where a macro and its arguments wrote together what is wrong, the place is in the macro.
macro_rules! make {
    ($n:ident) => {
        struct $n; //~ ERROR
    };
}
make!(A);
make!(A);
struct F;
impl F { const V: i32 = 0; }
macro_rules! numbers {
    ($s:ident) => {
        enum E {
            A = $s::V, //~ ERROR
        }
    };
}
numbers!(F);
macro_rules! file {
    ($i:ident) => {
        mod $i; //~ ERROR
    };
}
fn unit() {}
async fn tail() -> i32 {
    let _ = 1;
    unit() //~ ERROR
}
fn main() {
    file!(foo);
}
