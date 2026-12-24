fn f<'b, T>(_: &'b T)
where
    T: for<'a> 'b, //~ ERROR
{
}

fn main() {}
