// A struct expression and a pattern may name the struct by an associated type with arguments, also only lifetimes
// (bevy_ecs). The arguments count: `field` is a `u16`.
struct Plain {
    value: u8,
}
struct Wrap<'a, U> {
    field: U,
    of: Option<&'a u8>,
}
trait Has {
    type Bare;
    type Lent<'a>;
    type With<'a, U>
    where
        U: 'a;
    fn bare() -> Self::Bare;
    fn lent<'a>(x: &'a u8) -> Self::Lent<'a>;
    fn with(x: &u8) -> Self::With<'_, u16>;
    fn apart(x: Self::Lent<'_>) -> u32;
}
struct A;
impl Has for A {
    type Bare = Plain;
    type Lent<'a> = Wrap<'a, u32>;
    type With<'a, U>
        = Wrap<'a, U>
    where
        U: 'a;
    fn bare() -> Plain {
        Self::Bare { value: 1 }
    }
    fn lent<'a>(x: &'a u8) -> Self::Lent<'a> {
        Self::Lent::<'a> { field: 2, of: Some(x) }
    }
    fn with(x: &u8) -> Self::With<'_, u16> {
        let one = Self::With::<'_, u16> { field: 3, of: Some(x) };
        println!("{}", size_of_val(&one.field));
        one
    }
    fn apart(x: Self::Lent<'_>) -> u32 {
        let Self::Lent::<'_> { field, of } = x;
        field + *of.unwrap() as u32
    }
}
fn main() {
    let x = 7;
    println!("{} {} {}", A::bare().value, A::with(&x).field, A::apart(A::lent(&x)));
}
