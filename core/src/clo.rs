//! Closures and calls of values. A closure's body is compiled where it stands, into a `Body` of its own that shares the
//! inference table with the enclosing fn. What it captures, and how, is read off the finished IR; only then is the
//! closure value built. See docs/design/closures.md.
use super::*;
use crate::lex::Token;
use crate::util::Settled;

/// A closure of the fn being checked. Its types may still be inferred.
pub struct PClo {
    pub id: CloId,
    pub kind: CloKind,
    pub params: Ty,
    pub ret: Ty,
    pub caps: Vec<Ty>,
    pub real: Vec<Ty>, // see `Clo::real`; of `CORO` these and then `Clo::inner`
    pub tok: u32,
    pub at: Vec<u32>, // see `Clo::at`
    pub lends: bool,  // see `Clo::lends`
    pub body: Body,
    pub why: [(u32, u8); 2], // why it is not `Fn`, and not `FnMut`: the first use, and how
    pub once: bool,          // it was made where only `FnOnce` is asked for: so it is no more, whatever its body does
}
pub(super) const MOVE_: u8 = 2;
/// Notes taken while the body of a closure is compiled.
#[derive(Default)]
pub struct Notes {
    /// Accesses to variables of enclosing bodies: (instruction with the variable's address, variable).
    roots: Vec<(u32, u32)>,
    /// Uses that the IR does not show: (address, offset, use, type of the place).
    uses: Vec<(Ref, u32, u8, Ty)>,
    /// References whose use as a value is among those.
    taken: Vec<u32>,
    /// Reads that move nothing, whatever the type.
    peeks: Vec<u32>,
    /// The last of the instructions that `Fx::round` has made for the address of a field that is an object.
    ends: Vec<u32>,
    /// With drops, whose order this decides: all accesses to variables, as in `roots`, also those that were not kept.
    order: Vec<(u32, u32)>,
    /// Loads of the pointer of a box, whose type this is.
    boxes: Vec<(u32, Ty)>,
    /// Loads of a `&mut` of this type that is lent as a `&` or `*const`.
    lent: Vec<(u32, Ty)>,
    /// The same as `boxes` where the pointer is copied, as it is one that may be fat by instance: from where.
    copied: Vec<(Ref, u32, Ty)>,
    /// Where the accesses in `roots` are written, and `PClo::why`.
    at: Vec<u32>,
    why: [(u32, u8); 2],
    /// What the rules since 2021 would change: see migrate.rs.
    changes: u8,
    /// For `trim`, of the lists in the order there.
    settled: Settled<8>,
}
/// `size` bytes at `off` from node `node`.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    node: u32,
    off: u32,
    size: u64,
    ty: Ty,
}
/// A captured place: its value, or a reference to it. `reborrow`: the value is a reference, of which only the target is
/// borrowed. `bx`: it is the pointer in a box of that type.
#[derive(Clone, Copy)]
struct Item {
    var: u32,
    at: Place,
    val: bool,
    mode: u8,
    reborrow: bool,
    bx: Ty,
}
struct Use {
    acc: u32,
    it: Item,
}
type Addr = (u32, u32, u32);
/// Buffers of `captures`, kept from closure to closure.
#[derive(Default)]
pub struct Scratch {
    im: Vec<Addr>,
    lm: Vec<Addr>,
    nset: Vec<u8>,
    peek: Vec<bool>,
    taken: Vec<bool>,
    uses: Vec<Use>,
    of: Vec<u32>,
}

impl Fx<'_> {
    /// Publishes the closures of the fn, now that all types are known.
    #[inline(never)]
    pub(super) fn finish_closures(&mut self) {
        let g = self.g;
        let mut l = std::mem::take(&mut self.pclos);
        for (n, c) in l.iter().enumerate() {
            // One of an image is as it was: others may be looking at it.
            if let Some(args) = self.made_for {
                g.wclos.lock().unwrap().insert((self.cur.unwrap(), n as u32, args), c.id);
            }
            if c.id < g.base.clos {
                continue;
            }
            if self.made_for.is_none() {
                let x = &g.clos[c.id];
                let up = x.up.peek();
                x.sibling
                    .set(l[..n].iter().filter(|c| g.clos[c.id].up.peek() == up).count() as u32);
                let within = match (self.cur, crate::pre::Reading::of()) {
                    (Some(f), _) => CloIn::Fn(f, n as u32),
                    (None, Some(c)) => CloIn::Const(c),
                    (None, None) => CloIn::Other,
                };
                x.within.set(within.into());
            }
            if (!c.kind.is_block() || c.kind.is_coroutine())
                && [c.params, c.ret].iter().chain(&c.real).any(|t| g.has_closure(*t, c.id))
            {
                fail(c.tok, "closure/coroutine type that references itself");
            }
            let caps0 = g.add_list(&c.caps);
            let x = &g.clos[c.id];
            if c.kind.is_block() {
                x.inner.set(g.add_list(&c.real[x.st.peek() as usize..]));
                x.at.set(g.states.extend(&c.at));
            }
            x.lends.set(c.lends);
            x.caps.set(caps0);
            x.params.set(c.params);
            x.ret.set(c.ret);
            x.real.set(if c.real == c.caps { caps0 } else { g.add_list(&c.real) });
            x.kind.set(c.kind);
        }
        if let Some(cur) = self
            .cur
            .filter(|f| self.made_for.is_none() && g.fns[*f].np != 0 && !l.is_empty())
        {
            let of = l.iter().enumerate().map(|(n, c)| ((cur, n as u32), c.id));
            g.first_clos.lock().unwrap().extend(of);
        }
        for c in &mut l {
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            self.b.settle(g);
            if !self.b.arrs.is_empty() {
                crate::arrays::arrays(g, &mut self.b);
            }
            self.verify(crate::verify::Step::Finished);
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            g.set_clo_kept(c.id, self.b.keep(g));
            std::mem::swap(&mut self.b, &mut c.body);
        }
        self.pool.extend(l.drain(..).map(|c| c.body));
        self.pclos = l;
    }
    // ------------------------------------------------------------ callable types
    /// What this body knows of the closure `t`, if it is one of its own.
    pub(super) fn own_closure(&self, t: Ty) -> Option<&PClo> {
        let Some(Tk::Closure(c, _)) = self.g.itself(t) else {
            return None;
        };
        self.pclos.binary_search_by_key(&c, |x| x.id).ok().map(|i| &self.pclos[i])
    }
    pub(super) fn clo_of(&self, t: Ty) -> &PClo {
        self.own_closure(t).expect("a closure of this body")
    }

    // ------------------------------------------------------------ fn values

    /// Has the crate that is read, which may be another one, this feature?
    pub fn has_feat(&self, f: Feature) -> bool {
        match crate::image::away() {
            None => self.g.feat(f),
            Some(m) => self.g.crates.iter().any(|c| c.root == m && c.feats.has(f)),
        }
    }

    // ------------------------------------------------------------ arguments

    // ------------------------------------------------------------ closures

    // ------------------------------------------------------------ captures

    // ------------------------------------------------------------ end of the enclosing fn
}
