    pub fn unset() -> u32 {
        crate::cfg::switch! {
            #[cfg(target_arch = "x86")] => { let n = 1; n }
            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))] => { let n = unsafe { let mut t: u32; t = 5; t }; n + 1 }
            _ => { panic!("none") }
        }
    }

