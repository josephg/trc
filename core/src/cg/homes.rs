//! Which locals get a register for their life, and which a place in the frame.
use super::*;

/// Where a local lives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lives {
    /// Nobody reads it.
    Nowhere,
    Register(u32),
    /// So far from the stack pointer.
    Frame(i32),
}
/// `Lives` in 4 bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct LivesBits(i32);
impl LivesBits {
    pub const NOWHERE: LivesBits = LivesBits(i32::MAX);
    #[inline(always)]
    pub fn register(r: u32) -> LivesBits {
        LivesBits(r as i32)
    }
    /// Below `LARGEST_FRAME`.
    #[inline(always)]
    pub fn frame(at: u32) -> LivesBits {
        LivesBits(!(at as i32))
    }
    #[inline(always)]
    pub fn get(self) -> Lives {
        if self.0 < 0 {
            Lives::Frame(!self.0)
        } else if self.is_nowhere() {
            Lives::Nowhere
        } else {
            Lives::Register(self.0 as u32)
        }
    }
    #[inline(always)]
    pub fn is_nowhere(self) -> bool {
        self == Self::NOWHERE
    }
    #[inline(always)]
    pub fn is_register(self) -> bool {
        self.0 >= 0 && !self.is_nowhere()
    }
    #[inline(always)]
    pub fn is_in_frame(self) -> bool {
        self.0 < 0
    }
    /// Where it is in the frame, of a local that lives there.
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn in_frame(self) -> i32 {
        debug_assert!(self.is_in_frame(), "a local that is not in the frame: {:?}", self.get());
        !self.0
    }
}

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// Is something in the frame aligned to more than the stack is?
    pub fn over(&self) -> bool {
        self.aligns > 31
    }
    /// Decides where each local lives. Gives how much of the frame that takes, with what goes out on the stack.
    pub fn homes(&mut self, g: &G, b: &Ir) -> u32 {
        // What a panic drops has to outlive the call of its check.
        self.leaf = b.ncalls == 0
            && !b
                .nodes
                .iter()
                .any(|n| n.x & N_STATE != 0 || n.x & N_TO == 0 && g.needs_drop(res(g, b.ltres, n.ty)));
        let quiet = self.leaf && b.ndrops != 0; // its only calls were drops, which turned out to do nothing
        let mem = self.homes_in_frame(g, b);
        let held = if self.over() {
            self.leaf = false;
            Self::KEEPSP
        } else {
            0
        };
        self.saved = Self::CALLEE & held;
        self.busy = held;
        let avail = self.homes_of_params(b);
        if b.unsorted {
            self.keys.sort_unstable();
        }
        let mem = self.homes_in_registers(b, mem, avail, held, quiet);
        self.stats.locals += self.keys.len();
        mem
    }

    /// Those that have to be in memory. The others go to `keys`: where the life of each begins.
    fn homes_in_frame(&mut self, g: &G, b: &Ir) -> u32 {
        self.aligns = if self.out_align > 16 { self.out_align } else { 0 };
        let n = b.locals.len();
        self.home.clear();
        self.home.resize(n, LivesBits::NOWHERE);
        self.kinds.clear();
        self.kinds.resize(n, KPTR);
        self.keys.clear();
        let mut mem = (b.max_args.saturating_sub(Self::NARG as u32) * 8).max(self.out);
        let mut pair = false;
        for i in 0..n {
            let l = b.locals[i];
            if l.end == 0 && l.weight == 0 && !pair {
                continue;
            }
            let lay = if l.ty == Ty::NONE {
                Layout { size: 8, lg: 3, kind: KPTR }
            } else {
                g.layout(res(g, b.ltres, l.ty))
            };
            if lay.kind != 0 {
                self.kinds[i] = lay.kind;
            }
            if l.flags & MEM != 0 || pair {
                let (mut sz, mut al) = if lay.kind == 0 { (lay.size, lay.align()) } else { (8, 8) };
                if l.flags & DFLAG != 0 && l.ty != Ty::NONE {
                    if !g.needs_drop(res(g, b.ltres, l.ty)) {
                        continue;
                    }
                    (sz, al) = (1, 1);
                }
                self.aligns |= al;
                let at = (mem as u64).next_multiple_of(al as u64);
                if at + sz as u64 > LARGEST_FRAME as u64 {
                    // Where it is does not matter then.
                    self.too_large = true;
                    self.home[i] = LivesBits::frame(0);
                } else {
                    self.home[i] = LivesBits::frame(at as u32);
                    mem = at as u32 + sz;
                }
                pair = l.flags & PAIR != 0;
                continue;
            }
            self.keys.push((l.start, i as u32));
        }
        (mem + 7) & !7
    }

    /// Parameters of a leaf stay in the registers that they come in. Gives the registers that are left for locals.
    fn homes_of_params(&mut self, b: &Ir) -> u64 {
        if b.cabi {
            let avail = if self.leaf {
                Self::ARGS & Self::LEAF | Self::LOCALS
            } else {
                Self::LOCALS
            };
            return avail & !Self::ARGS;
        }
        if !self.leaf {
            return Self::LOCALS;
        }
        let mut avail = Self::ARGS & Self::LEAF | Self::LOCALS;
        for (i, &p) in b.params.iter().enumerate().take(Self::NARG) {
            avail &= !(1 << Self::arg(i));
            if p >> 30 == PM_REG
                && self.kinds[p as usize] & FL == 0
                && self.home[p as usize].is_nowhere()
                && b.locals[p as usize].end != 0
            {
                self.home[p as usize] = LivesBits::register(Self::arg(i));
                self.busy |= 1 << Self::arg(i);
            }
        }
        avail
    }

    /// Extends ranges over loops, then a linear scan with eviction by weight. `quiet`: nothing is really called.
    fn homes_in_registers(&mut self, b: &Ir, mut mem: u32, avail: u64, held: u64, quiet: bool) -> u32 {
        // Who has each register, and until when.
        let mut taken = [Taken { until: 0, local: 0 }; 64];
        for k in 0..self.keys.len() {
            let (start, i) = self.keys[k];
            if !self.home[i as usize].is_nowhere() {
                continue;
            }
            let mut l = b.locals[i as usize];
            let lp = b.loops[l.loopid as usize];
            if lp.end > l.end {
                l.end = lp.end;
                l.call_e = lp.calls;
            }
            let (avail, callee) = if self.kinds[i as usize] & FL == 0 {
                (avail, Self::CALLEE & !held)
            } else {
                (Self::FLOCALS, Self::FCALLEE)
            };
            let free = |set: u64| each_bit(set).find(|r| taken[*r as usize].until <= start);
            let crosses = l.call_s != l.call_e && !quiet;
            let any = if crosses {
                None
            } else {
                free(avail & !Self::LAST).or_else(|| free(avail & Self::LAST))
            };
            let r = match any.or_else(|| free(callee)) {
                Some(r) => r,
                None => {
                    // All taken: the lightest value goes to the frame.
                    let weight = |r: &u32| b.locals[taken[*r as usize].local as usize].weight;
                    let lightest = each_bit(callee).min_by_key(weight).filter(|r| weight(r) < l.weight);
                    let out = lightest.map_or(i, |r| taken[r as usize].local);
                    self.home[out as usize] = LivesBits::frame(mem);
                    mem += 8;
                    let Some(r) = lightest else { continue };
                    r
                }
            };
            self.home[i as usize] = LivesBits::register(r);
            self.busy |= 1 << r;
            taken[r as usize] = Taken { until: l.end + 1, local: i };
            if callee >> r & 1 != 0 {
                self.saved |= 1 << r;
            }
            self.stats.reglocals += 1;
        }
        mem
    }
}

/// Local `local` has a register up to there. Nobody has it before the first one.
#[derive(Clone, Copy)]
struct Taken {
    until: u32,
    local: u32,
}

/// The numbers of the bits that are set, from below.
#[inline(always)]
fn each_bit(mut set: u64) -> impl Iterator<Item = u32> {
    std::iter::from_fn(move || {
        let r = (set != 0).then(|| set.trailing_zeros())?;
        set &= set - 1;
        Some(r)
    })
}
