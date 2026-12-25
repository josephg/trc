// A `ty` fragment that is a path may be the name of an attribute or of what is derived, as in icu_locale_core.
macro_rules! with { ($a:ty, $d:ty, $n:ident) => { #[$a] #[derive($d, Debug)] struct $n(u8); } }
with!(non_exhaustive, Clone, A);
macro_rules! make {
    ($([$derive:ty])? $n:ident { $($([$attr:ty])? $v:ident),* }) => {
        #[derive(Debug)] $(#[derive($derive)])? enum $n { $($(#[$attr])? $v),* }
    };
}
make! { [Default] E { A, [default] B } }
fn main() { println!("{:?} {:?}", E::default(), E::A); let a = A(1); println!("{:?}", a.clone()); }
