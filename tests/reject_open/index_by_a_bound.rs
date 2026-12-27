// Only the bound counts for `[T]` here, not that a slice has an index anyway.
fn f<T>(it: &[T])
where
    [T]: std::ops::Index<bool>,
{
    let _ = &it[0]; //~ ERROR mismatched types
}

fn main() {}
