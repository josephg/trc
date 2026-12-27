// See index_by_a_bound.rs.
fn f<T>(it: &[T])
where
    [T]: std::ops::Index<bool>,
{
    let _ = &it[true];
}

fn main() {}
