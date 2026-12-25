// The name of an attribute may be a fragment of kind `ty` (icu_locale_core).
macro_rules! make {
    ($([$derive:ty])? $n:ident { $($([$attr:ty])? $v:ident),* }) => {
        #[derive(Debug)] $(#[derive($derive)])? enum $n { $($(#[$attr])? $v),* }
    };
}
make! { [Default] E { A, [default] B } }
fn main() { println!("{:?} {:?}", E::default(), E::A); }
