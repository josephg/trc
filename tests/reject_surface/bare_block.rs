fn main() { drop(1); #[no_implicit_prelude] mod m { struct S; impl Clone for S {} } }
