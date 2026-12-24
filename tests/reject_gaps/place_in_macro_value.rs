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
fn unit() {}
async fn tail() -> i32 {
    let _ = 1;
    unit() //~ ERROR
}
fn main() {}
