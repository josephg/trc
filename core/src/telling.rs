//! How the types of the compiler lie in a `Told`.
use crate::glob::*;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8};

/// What drops a value of a type: what to call, and an offset, if that is known.
#[derive(Clone, Copy, Default)]
pub struct DropCode(pub Option<(CodeRef, u32)>);
derust_rows::words! {
    GiverBits: AtomicU32, x => x.bits(), b => GiverBits::of_bits(b);
    AliasIs: AtomicU8, x => x as u8, b => {
        const READING: u8 = AliasIs::Reading as u8;
        const READ: u8 = AliasIs::Read as u8;
        const NOT_WELL_FORMED: u8 = AliasIs::NotWellFormed as u8;
        match b {
            READING => AliasIs::Reading,
            READ => AliasIs::Read,
            NOT_WELL_FORMED => AliasIs::NotWellFormed,
            _ => AliasIs::Unread,
        }
    };
    List: AtomicU64, x => x.bits(), b => List::of_bits(b);
    CloInBits: AtomicU64, x => x.bits(), b => CloInBits::of_bits(b);
    CloKind: AtomicU8, x => x as u8, b => {
        const ALL: [CloKind; 9] = {
            use CloKind::*;
            [Unread, FnOnce, FnMut, Fn, Async, Gen, AsyncGen, Coroutine, StaticCoroutine]
        };
        *ALL.get(b as usize).unwrap_or(&CloKind::Unread)
    };
    DiscIs: AtomicU8, x => x as u8, b => {
        const ALL: [DiscIs; 4] = [DiscIs::Unknown, DiscIs::Evaluating, DiscIs::Known, DiscIs::KnownWide];
        *ALL.get(b as usize).unwrap_or(&DiscIs::Unknown)
    };
    FnId: AtomicU32, x => x.bits(), b => FnId::at(b);
    ModId: AtomicU32, x => x.bits(), b => ModId::at(b);
    ModuleRun: AtomicU64, x => (x.first.bits() as u64) << 32 | x.n as u64,
        b => ModuleRun { first: ModId::at((b >> 32) as u32), n: b as u32 };
    Holds: AtomicU8, x => x.bits(), b => Holds::of_bits(b);
    Nature: AtomicU8, x => x.bits(), b => Nature::of_bits(b);
    Ty: AtomicU32, x => x.bits(), b => Ty::of_bits(b);
    CallableBits: AtomicU32, x => x.bits(), b => CallableBits::of_bits(b);
    // A row that nobody has written, which is 0, says that it is not known.
    Layout: AtomicU64, x => x.pack() ^ UNSET.pack(), b => Layout::unpack(b ^ UNSET.pack());
    // What to call, and an offset: `None` is 0.
    DropCode: AtomicU64, x => x.0.map_or(0, |(code, off)| (code.bits() as u64) << 32 | (off + 1) as u64),
        b => {
        DropCode((b != 0).then(|| (CodeRef::from_bits((b >> 32) as u32), b as u32 - 1)))
    };
    ValueIs: AtomicU8, x => x as u8, b => {
        const EVALUATING: u8 = ValueIs::Evaluating as u8;
        const KNOWN: u8 = ValueIs::Known as u8;
        match b {
            KNOWN => ValueIs::Known,
            EVALUATING => ValueIs::Evaluating,
            _ => ValueIs::Unknown,
        }
    };
}

