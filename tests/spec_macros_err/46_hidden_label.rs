// E0426: nor the caller those of the macro
macro_rules! m {
    ($e:expr) => {
        'a: loop {
            if true {
                break 'a;
            }
            $e;
        }
    };
}
fn main() {
    m!(break 'a);
}
