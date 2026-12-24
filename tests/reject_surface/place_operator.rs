fn bar(_a: i32, _b: i32) {}
fn main() {
    let _x = 1u32 + //~ ERROR the trait bound `u32: Add<()>` is not satisfied
        bar(1,
            2);
}
