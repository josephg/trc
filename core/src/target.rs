//! What differs between the targets, as far as the front end is concerned. Code generators and linkers know their own.
//! Every compiler has all targets; nothing that affects the output may depend on the host.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arch {
    Arm64,
    X64,
    Wasm32,
}
/// Scalars are aligned to their size everywhere, also 8 and 16 byte integers on wasm32, so the width of a pointer
/// settles all layouts.
pub struct Target {
    pub name: &'static str,
    pub arch: Arch,
    /// For files made for one target: never changes, never used again
    pub id: u8,
    /// log2 of the size of a pointer in bytes
    pub lg: u8,
    /// What `cfg` says, as rustc does
    arch_name: &'static str,
    pub os: &'static str,
    pub family: &'static str,
    vendor: &'static str,
    env: &'static str,
    pub base: &'static str,
}
/// Of the rules in `G::layout`: goes up when they change. Goes into the head of files that hold layouts, with `id`.
#[allow(dead_code)]
pub const LAYOUT: u32 = 2;
pub const TARGETS: [Target; 5] = [
    Target {
        name: "aarch64-apple-darwin",
        arch: Arch::Arm64,
        id: 1,
        lg: 3,
        arch_name: "aarch64",
        os: "macos",
        family: "unix",
        vendor: "apple",
        env: "",
        base:
            "aes crc dit dotprod dpb dpb2 fcma fhm flagm fp16 frintts jsconv lor lse neon paca pacg pan pmuv3 ras rcpc \
        rcpc2 rdm sb sha2 sha3 ssbs vh",
    },
    Target {
        name: "x86_64-unknown-linux-gnu",
        arch: Arch::X64,
        id: 2,
        lg: 3,
        arch_name: "x86_64",
        os: "linux",
        family: "unix",
        vendor: "unknown",
        env: "gnu",
        base: "fxsr sse sse2",
    },
    Target {
        name: "wasm32-wasip1",
        arch: Arch::Wasm32,
        id: 3,
        lg: 2,
        arch_name: "wasm32",
        os: "wasi",
        family: "wasm",
        vendor: "unknown",
        env: "p1",
        base: "bulk-memory crt-static multivalue mutable-globals nontrapping-fptoint reference-types sign-ext",
    },
    Target {
        name: "wasm32-unknown-unknown",
        arch: Arch::Wasm32,
        id: 4,
        lg: 2,
        arch_name: "wasm32",
        os: "unknown",
        family: "wasm",
        vendor: "unknown",
        env: "",
        base: "bulk-memory multivalue mutable-globals nontrapping-fptoint reference-types sign-ext",
    },
    Target {
        name: "x86_64-unknown-freebsd",
        arch: Arch::X64,
        id: 5,
        lg: 3,
        arch_name: "x86_64",
        os: "freebsd",
        family: "unix",
        vendor: "unknown",
        env: "",
        base: "fxsr sse sse2",
    },
];
impl Target {
    pub fn is_unix(&self) -> bool {
        self.family == "unix"
    }
    /// Can a panic be caught there?
    pub fn unwinds(&self) -> bool {
        self.arch != Arch::Wasm32
    }
    /// What is set for `cfg`, as rustc prints it. What is the case for the checks is also asked where fns of the crate
    /// are compiled in others, see `Fx::checks`.
    pub fn cfgs(&self, asserts: bool, over: bool, ub: bool, unwind: bool, features: &[String]) -> Vec<String> {
        let mut l = vec![
            "debug_assertions".to_string(),
            format!("panic=\"{}\"", if unwind { "unwind" } else { "abort" }),
            "target_endian=\"little\"".into(),
            "target_abi=\"\"".into(),
        ];
        for (n, on) in [("overflow_checks", over), ("ub_checks", ub)] {
            if on {
                l.push(n.into());
            }
        }
        if self.is_unix() {
            l.push("unix".into());
        }
        for (n, v) in [
            ("arch", self.arch_name),
            ("os", self.os),
            ("family", self.family),
            ("vendor", self.vendor),
            ("env", self.env),
            ("pointer_width", if self.lg == 3 { "64" } else { "32" }),
        ] {
            l.push(format!("target_{n}=\"{v}\""));
        }
        for n in ["8", "16", "32", "64", "128", "ptr"] {
            if n != "128" || self.arch == Arch::Arm64 {
                l.push(format!("target_has_atomic=\"{n}\""));
                l.push(format!("target_has_atomic_primitive_alignment=\"{n}\""));
                l.push(format!("target_has_atomic_load_store=\"{n}\""));
            }
        }
        l.extend(["f16", "f16_math", "f128"].map(|n| format!("target_has_reliable_{n}")));
        l.push(format!(
            "target_object_format=\"{}\"",
            if self.arch == Arch::Wasm32 {
                "wasm"
            } else if self.os == "macos" {
                "mach-o"
            } else {
                "elf"
            }
        ));
        if !asserts {
            l.remove(0);
        }
        for n in features {
            l.push(format!("target_feature=\"{n}\""));
        }
        l
    }
}
pub fn find(name: &str) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.name == name)
}
/// The machine this compiler runs on.
pub fn host() -> &'static Target {
    &TARGETS[if cfg!(target_os = "linux") {
        1
    } else if cfg!(target_os = "freebsd") {
        4
    } else {
        0
    }]
}
