//! Closures and calls of values. A closure's body is compiled where it stands, into a `Body` of its own that shares the
//! inference table with the enclosing fn. What it captures, and how, is read off the finished IR; only then is the
//! closure value built. See docs/design/closures.md.
use super::*;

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
impl PClo {
    /// Fills in its row. The kind comes last: with it all else counts as known.
    pub(super) fn tell(&self, g: &G) {
        let x = &g.clos[self.id];
        let caps = g.add_list(&self.caps);
        x.lends.set(self.lends);
        x.caps.set(caps);
        x.params.set(self.params);
        x.ret.set(self.ret);
        x.real.set(if self.real == self.caps { caps } else { g.add_list(&self.real) });
        x.kind.set(self.kind);
    }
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
            let x = &g.clos[c.id];
            if c.kind.is_block() {
                x.inner.set(g.add_list(&c.real[x.st.peek() as usize..]));
                x.at.set(g.states.extend(&c.at));
            }
            if x.kind.peek() == CloKind::Unread || c.kind.is_block() {
                c.tell(g)
            }
        }
        if let Some(cur) = self
            .cur
            .filter(|f| self.made_for.is_none() && g.fns[*f].is_generic() && !l.is_empty())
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

    // ------------------------------------------------------------ fn values

    // ------------------------------------------------------------ arguments

    // ------------------------------------------------------------ closures

    // ------------------------------------------------------------ captures

    // ------------------------------------------------------------ end of the enclosing fn
}
