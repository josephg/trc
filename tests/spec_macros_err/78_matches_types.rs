// E0308: matches! with a pattern of another type
fn main() {
    let a = 1i64;
    let _x = matches!(a, 'a');
}
