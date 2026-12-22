//! What differs between the targets, as far as the front end is concerned. Code generators and linkers know their own.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arch { Arm64, X64, Wasm32 }
pub struct Target { pub name: &'static str, pub arch: Arch, /// log2 of the size of a pointer in bytes
    pub lg: u8 }
pub const TARGETS: [Target; 4] = [
    Target { name: "aarch64-apple-darwin", arch: Arch::Arm64, lg: 3 },
    Target { name: "x86_64-unknown-linux-gnu", arch: Arch::X64, lg: 3 },
    Target { name: "wasm32-wasip1", arch: Arch::Wasm32, lg: 2 },
    Target { name: "wasm32-unknown-unknown", arch: Arch::Wasm32, lg: 2 },
];
pub fn find(name: &str) -> Option<&'static Target> { TARGETS.iter().find(|t| t.name == name) }
/// The machine this compiler runs on.
pub fn host() -> &'static Target { &TARGETS[cfg!(target_arch = "x86_64") as usize] }
