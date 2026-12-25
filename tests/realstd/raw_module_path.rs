// `module_path!()` writes a name that is a keyword with `r#`, `type_name` without.
pub mod r#enum {
    pub struct r#type;
    pub fn r#fn() {}
    pub trait r#trait { fn r#in(&self) {} }
    impl r#trait for u8 {}
    pub fn path() -> &'static str { module_path!() }
    pub mod r#match { pub mod plain { pub fn path() -> &'static str { module_path!() } } }
    #[derive(Debug, Default)] pub struct Fields { pub r#match: u8 }
}
fn main() {
    println!("{} {}", r#enum::path(), r#enum::r#match::plain::path());
    println!("{} {}", std::any::type_name::<r#enum::r#type>(), std::any::type_name_of_val(&r#enum::r#fn));
    println!("{} {:?} {}", std::any::type_name::<dyn r#enum::r#trait>(), r#enum::Fields::default(), stringify!(r#enum));
    r#enum::r#trait::r#in(&1u8);
}
