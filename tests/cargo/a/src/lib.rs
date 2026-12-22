pub mod m; #[cfg(feature = "extra")] pub fn extra() { io::n(5); } #[macro_export] macro_rules! say { ($e:expr) => { $crate::m::say($e) } }
