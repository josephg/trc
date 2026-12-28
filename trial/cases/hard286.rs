use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn run(f: impl FnOnce() -> u8) -> u8 { f() }
fn main() { let mut g = None; let mut i = 0; while i < 3 { let d = D(i); if let Some(h) = g { show!(run(h)) } g = Some(move || d.0); i += 1; } show!("end"); }
