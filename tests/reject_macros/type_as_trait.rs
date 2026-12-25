macro_rules! q { ($a:ty as $t:ty) => { <$a as $t>::Owned } }
fn main() { let _: q!(str as ToOwned) = String::new(); let _: q!(str as !); }
