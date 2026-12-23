// error: type annotations needed
#![feature(marker_trait_attr)] #[marker] trait A {} impl<'a> A for (&'static (), &'a ()) {} impl<'a> A for (&'a (), &'static ()) {} fn main() {}
