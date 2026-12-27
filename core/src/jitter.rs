//! For tests of what threads do together: with `DERUST_JITTER=SEED` a thread stops for a moment, by chance, where the
//! order of threads matters. `DERUST_JITTER=NAME=MICROSECONDS,..` stops it for so long at the points of that name,
//! which makes threads meet that would do so once in a thousand times. Only in a build with debug assertions; in others
//! there is nothing of it.

/// A point with a name: something was claimed, is about to be published, or will be waited for.
#[inline(always)]
pub fn point(_name: &'static str) {
    #[cfg(debug_assertions)]
    on::point(_name);
}

#[cfg(debug_assertions)]
mod on {
    use std::sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        LazyLock,
    };
    use std::time::Duration;

    enum Plan {
        Chance(u64),
        Named(Vec<(String, u64)>),
    }
    static PLAN: LazyLock<Option<Plan>> = LazyLock::new(|| {
        let text = std::env::var("DERUST_JITTER").ok()?;
        if let Ok(seed) = text.parse() {
            return Some(Plan::Chance(seed));
        }
        let named = text.split(',').filter_map(|x| x.split_once('='));
        Some(Plan::Named(named.filter_map(|(n, t)| Some((n.into(), t.parse().ok()?))).collect()))
    });

    pub fn point(name: &str) {
        let Some(plan) = &*PLAN else { return };
        match plan {
            Plan::Named(l) => {
                if l.iter().any(|x| x.0 == "trace") {
                    eprintln!("{:?} {name}", std::thread::current().id());
                }
                if let Some(x) = l.iter().find(|x| x.0 == name) {
                    std::thread::sleep(Duration::from_micros(x.1));
                }
            }
            Plan::Chance(seed) => {
                static TURN: AtomicU64 = AtomicU64::new(0);
                let n = crate::util::mix(seed ^ TURN.fetch_add(1, Relaxed), 0x9E37_79B9_7F4A_7C15) >> 32;
                match n % 64 {
                    0 => std::thread::sleep(Duration::from_micros(n >> 6 & 255)),
                    1..=8 => std::thread::yield_now(),
                    _ => {}
                }
            }
        }
    }
}
