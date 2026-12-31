// Attributes of items that stand within a body.
fn main() {
    #[track_caller] //~ ERROR the `track_caller` attribute cannot be used on statements
    let _a = 1;
}
fn b() {
    #[inline] //~ ERROR the `inline` attribute cannot be used on statements
    let _x = 1;
}
fn c() {
    #[non_exhaustive] //~ ERROR the `non_exhaustive` attribute cannot be used on statements
    let _y = 2;
}
