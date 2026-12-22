struct R<'a>(&'a u8);
use R as Q3; fn f() -> Q3 { loop {} } fn main() {}
