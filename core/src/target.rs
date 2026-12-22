//! What differs between the targets, as far as the front end is concerned. Code generators and linkers know their own. Every compiler
//! has all targets; nothing that affects the output may depend on the host.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arch { Arm64, X64, Wasm32 }
pub struct Target { pub name: &'static str, pub arch: Arch, /// log2 of the size of a pointer in bytes
    pub lg: u8, /// What `cfg` says, as rustc does
    arch_name: &'static str, os: &'static str, family: &'static str, vendor: &'static str, env: &'static str }
pub const TARGETS: [Target; 4] = [
    Target { name: "aarch64-apple-darwin", arch: Arch::Arm64, lg: 3, arch_name: "aarch64", os: "macos", family: "unix", vendor: "apple", env: "" },
    Target { name: "x86_64-unknown-linux-gnu", arch: Arch::X64, lg: 3, arch_name: "x86_64", os: "linux", family: "unix", vendor: "unknown", env: "gnu" },
    Target { name: "wasm32-wasip1", arch: Arch::Wasm32, lg: 2, arch_name: "wasm32", os: "wasi", family: "wasm", vendor: "unknown", env: "p1" },
    Target { name: "wasm32-unknown-unknown", arch: Arch::Wasm32, lg: 2, arch_name: "wasm32", os: "unknown", family: "wasm", vendor: "unknown", env: "" },
];
impl Target {
    /// Does `cfg(name = "value")` hold?
    pub fn is(&self, name: &str, v: &[u8]) -> bool {
        let x = match name { "target_os" => self.os, "target_family" => self.family, "target_arch" => self.arch_name, "target_pointer_width" => if self.lg == 3 { "64" } else { "32" }, "target_endian" => "little", "target_vendor" => self.vendor, "target_env" => self.env, "panic" => "abort", _ => return false };
        x.as_bytes() == v
    }
}
pub fn find(name: &str) -> Option<&'static Target> { TARGETS.iter().find(|t| t.name == name) }
/// The machine this compiler runs on.
pub fn host() -> &'static Target { &TARGETS[cfg!(target_os = "linux") as usize] }
