// What an inherent impl without a fn says of its parameters must be well formed too.
trait Extra<T: Copy> {}
struct Pair<T, U>(T, U);
impl<T, U: Copy> Pair<T, U>
where
    T: Extra<U>,
{
    const A: u8 = 1;
}
impl<T, U> Pair<T, U>
where
    T: Extra<Vec<U>>, //~ ERROR
{
    const B: u8 = 1;
}
fn main() {}
