#![feature(explicit_tail_calls, coroutines, yeet_expr, return_type_notation, unsafe_binders, final_associated_functions)]
#![feature(gca_min_const_items, async_trait_bounds, where_clause_attrs, unsafe_fields)]
#![feature(impl_restriction, auto_traits, const_trait_impl)]
#![allow(incomplete_features)]
// What is cut out may have the syntax of the features that the crate asks for.
#[cfg(any())]
mod cut {
    fn a() {
        become b();
    }
    fn b() {
        static || 1;
    }
    fn c() {
        do yeet 1;
    }
    fn d<T>() where T: Tr<m(..): Send> {}
    type A = unsafe<> u8;
    trait T {
        final fn f() {}
    }
    fn e<T: Tr<C = 3>>() {}
    fn f<T: async Fn()>() {}
    fn g<T>() where #[a] T: X {}
    struct S {
        unsafe a: u8,
    }
    pub impl(crate) trait Restricted {}
    pub impl(in crate::cut) unsafe trait InPath {}
    pub impl(in super) auto trait Auto {}
    impl(self) const trait Const {}
    fn h() {
        g::<X = 'static + T>();
    }
}
fn main() {
    #[cfg(any())]
    become x();
    println!("1");
}
