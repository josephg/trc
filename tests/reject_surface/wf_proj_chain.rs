trait A1 { type T; } trait D { type T; } trait B { type T: D; fn f(_: &<Self::T as D>::T); } trait C<E> { type T<'a>: B; fn g<'a>(_: &<<Self::T<'a> as B>::T as A1>::T); } fn main() {}
