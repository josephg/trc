trait Copied<T: Copy> {}
trait Other {}

fn f<T, U>()
where
    T: Other,
    U: Other + Copied<u8>,
    T: Copied<U>, //~ ERROR
{
}

fn main() {}
