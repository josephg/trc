macro_rules! vi { ($n:ident, $l:ident) => { enum $n { A } static $l: &[u8] = &[1]; } }
macro_rules! de { ($a:ident $d:expr) => { vi! { K, V } struct Ev; impl Ev { fn g(&self) -> usize { let _ = K::A; V.len() } } Ev.g() + $d } }
pub fn f(x: bool) -> usize { if x { 1 } else { use std::net::IpAddr; de! { IpAddr 3 } } }
pub fn g(x: bool) -> usize { if x { 1 } else { de! { IpAddr 4 } } }
