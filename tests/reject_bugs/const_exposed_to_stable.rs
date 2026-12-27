// A `const` fn that is stable as one may not call one that is so only with a feature, though its crate has that.
#![feature(staged_api, foo)]
#![feature(rustc_attrs)]
#![allow(internal_features)]
#![stable(feature = "rust1", since = "1.0.0")]

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "foo", issue = "none")]
const fn unstable() -> u32 {
    42
}
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "rust1", since = "1.0.0")]
const fn stable() -> u32 {
    unstable() //~ ERROR cannot use `#[feature(foo)]`
}
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "foo", issue = "none")]
#[rustc_const_stable_indirect]
const fn indirect() -> u32 {
    unstable() //~ ERROR cannot use `#[feature(foo)]`
}

// These may: they say so, they are unstable too, or what they call is safe to call.
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "rust1", since = "1.0.0")]
#[rustc_allow_const_fn_unstable(foo)]
const fn allowed() -> u32 {
    unstable()
}
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "foo", issue = "none")]
const fn also_unstable() -> u32 {
    unstable()
}
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "rust1", since = "1.0.0")]
const fn calls_indirect() -> u32 {
    indirect()
}

fn main() {
    println!("{}", allowed() + also_unstable() + calls_indirect() + stable());
}
