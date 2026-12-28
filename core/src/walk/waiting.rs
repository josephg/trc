//! Must an item wait until a macro is known that is called in a body in it, as the call may make items?
use super::*;
use crate::lex::*;

/// What a body says of the names of macros.
#[derive(Default)]
struct BodyNames {
    /// Those that it defines or imports.
    local: Vec<u32>,
    /// Those in a `use` of which nobody knows yet what they are.
    ahead: Vec<u32>,
    /// Is there a glob of a module of this crate? And the modules of others that have one.
    has_globs: bool,
    libs: Vec<ModId>,
    /// Was there a call of a macro that defines others? They are found when the body is read.
    calls_definer: bool,
}
/// The call of a macro in a body.
#[derive(Clone, Copy)]
struct NamedCall {
    /// The last name in its path.
    at: u32,
    sym: u32,
    /// Is it called by its mere name?
    is_bare: bool,
    /// Is it in the arguments of another one?
    in_args: bool,
}
/// What is still to be read of an expansion: where it ends, and its `uses_behind`, once a call of a macro has asked for
/// them. It is asked for each call, so it is kept.
pub struct Rest {
    end: u32,
    uses: Option<Vec<UsedName>>,
}
struct UsedName {
    name: u32,
    /// The last place in a `use`.
    last: u32,
}
/// The names in each `use` at `q..end`, sorted.
fn uses_behind(g: &G, q: u32, end: u32) -> Vec<UsedName> {
    let (mut in_use, mut names) = (false, vec![]);
    for q in q..end {
        let t = g.tok(q);
        if t == kw(s::USE) {
            in_use = true;
        } else if t == k::SEMI {
            in_use = false;
        }
        if in_use && t.kind() == k::IDENT {
            names.push(UsedName { name: t.payload(), last: q });
        }
    }
    names.sort_unstable_by_key(|u| (u.name, !u.last));
    names.dedup_by_key(|u| u.name);
    names
}

impl Collect<'_> {
    /// Must the item at `start` become a hole for the macros called in bodies in it: because they make items, or since
    /// they are not known yet?
    #[inline]
    pub(super) fn must_wait(&mut self, start: u32) -> bool {
        let is_possible = match &self.what {
            Walks::Chunk(walk) => !walk.makers.is_empty(),
            Walks::Hole(_) => !self.g.mac.no_items(),
        };
        is_possible && self.has_maker(start)
    }
    #[cold]
    #[inline(never)]
    fn has_maker(&mut self, start: u32) -> bool {
        let g = self.g;
        if !g.item_at(start) || matches!(g.tok(start).kind(), k::MACID | k::PATH) {
            return false;
        }
        let mut q = start;
        if g.tok(q) == kw(s::PUB) {
            q += 1;
            if g.tok(q).kind() == k::LP {
                q += g.tok(q).payload() + 1;
            }
        }
        if g.tok(q) == kw(s::MOD) || g.tok(q) == kw(s::MACRO) {
            return false;
        }
        let end = g.skip_item(start);
        if let Walks::Chunk(walk) = &self.what {
            let next = walk.makers.partition_point(|q| *q < start);
            return walk.makers.get(next).is_some_and(|q| *q < end);
        }
        let noted = self.hole().x.uses.len();
        let waits = self.has_unknown(q, end);
        self.hole().x.uses.truncate(noted);
        waits
    }
    /// Must one of the bodies from number `from` on wait?
    pub(super) fn bodies_wait(&mut self, from: usize) -> bool {
        !self.in_chunk()
            && !self.g.mac.no_items()
            && (from..self.bodies.len()).any(|i| {
                let Body { open, end, .. } = self.bodies[i];
                self.has_unknown(open, end)
            })
    }
    /// Must the block of items at the cursor wait until the macros called in it, where an item is due, are known?
    pub(super) fn block_waits(&mut self) -> bool {
        if self.in_chunk() {
            return false;
        }
        let g = self.g;
        let (open, end) = (self.p, self.p + self.t().payload());
        let x = self.expander();
        let mut q = open + 1;
        while q < end {
            // What `cfg` leaves out is not called.
            if g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
                let (start, attributes) = item_attrs(g, q);
                if attributes.cut_out() {
                    q = g.skip_item(start);
                    continue;
                }
                q = start;
            }
            let t = g.tok(q);
            if matches!(g.tok(q - 1).kind(), k::LC | k::RC | k::RB | k::SEMI)
                && at_mac(g, q)
                && t != tok(k::MACID, s::MACRO_RULES)
            {
                let call = x.find(q);
                if x.held(&call) {
                    return true;
                }
                q = call.open;
                continue;
            }
            q += if opens(t) { t.payload() } else { 0 } + 1;
        }
        false
    }

    /// Is there a call at `start..end` of a macro that may make items and is not known yet? The modules that a `use`
    /// there names stay in `X::uses`.
    #[cold]
    #[inline(never)]
    fn has_unknown(&mut self, start: u32, end: u32) -> bool {
        let g = self.g;
        let mut names = self.body_names(start, end);
        let mut q = start;
        // Where the arguments end that `q` is in.
        let mut args = 0;
        while q < end {
            if g.tok(q) == k::HASH {
                if let Some(behind) = cut_out(g, q, end) {
                    q = behind;
                    continue;
                }
            }
            if q >= args && hollow(g, q) {
                q += g.tok(q).payload();
                continue;
            }
            if g.tok(q).kind() != k::MACID {
                q += 1;
                continue;
            }
            let sym = g.tok(q).payload();
            let call = NamedCall { at: q, sym, is_bare: g.tok(q - 1) != k::PATH, in_args: q < args };
            let open = call_group(g, q);
            let group = opens(g.tok(open)).then(|| open..open + g.tok(open).payload());
            if sym == s::MACRO_RULES {
                names.local.push(g.tok(q + 2).payload());
            } else if may_make_items(g, q) && !(call.is_bare && self.is_settled(sym, &names)) {
                if self.call_waits(call, start, end, &mut names) {
                    return true;
                }
            } else if call.is_bare && names.local.contains(&sym) {
                // It may define macros by the names that it is given.
                let given = group.clone().into_iter().flatten().filter(|q| g.tok(*q).kind() == k::IDENT);
                names.local.extend(given.map(|q| g.tok(q).payload()));
            }
            // There may be more of them in the arguments.
            q = open;
            if let Some(group) = group {
                args = args.max(group.end);
                if sym == s::MACRO_RULES {
                    q = group.end;
                }
            }
        }
        false
    }
    /// Must the body at `start..end` wait for the macro of `call` in it?
    fn call_waits(&mut self, call: NamedCall, start: u32, end: u32, names: &mut BodyNames) -> bool {
        let g = self.g;
        let NamedCall { at, sym, is_bare, in_args } = call;
        let is_last = g.mac.last.load(Relaxed);
        let x = self.expander();
        let m = x.find(call_start(g, at));
        let is_held = x.held(&m);
        names.calls_definer |= m.found.as_deref().is_some_and(|m| m.defines());
        if is_bare && !is_last && self.imports(sym, end) {
            return true;
        }
        names.calls_definer = names.calls_definer || is_bare && is_held && self.calls_definer(start, at);
        // What is in the arguments of a call may be cut out, by `cfg_select!` say, and what `in_bodies` only guesses to
        // come from a file may be defined by another macro of the body: in the end nothing waits for these.
        let is_guess = is_last && (in_args || g.mac.guess.get(sym as usize) == Some(&true));
        let may_be_local = is_bare && (names.has_globs || names.calls_definer);
        let is_ahead = is_bare && names.ahead.contains(&sym);
        if !is_ahead && (!is_held || may_be_local || is_guess) {
            return false;
        }
        if m.found.is_some() || !is_bare || !self.calls_definer(start, at) {
            return true;
        }
        names.calls_definer = true;
        false
    }
    /// Does the body itself, or a glob of a library in it, say what macro `sym` is?
    fn is_settled(&self, sym: u32, names: &BodyNames) -> bool {
        let from = self.m.settled();
        let has = |m: &ModId| self.g.lookup_vis(*m, MACSYM | sym, 0, from).0.is_some();
        names.local.contains(&sym) || names.libs.iter().any(has)
    }
    /// What the imports and `macro`s in the body at `q..end` say of names.
    fn body_names(&mut self, mut q: u32, end: u32) -> BodyNames {
        let g = self.g;
        let mut names = BodyNames::default();
        while q < end {
            if g.tok(q) == k::HASH {
                if let Some(behind) = cut_out(g, q, end) {
                    q = behind;
                    continue;
                }
            }
            if hollow(g, q) {
                q += g.tok(q).payload();
                continue;
            }
            if g.tok(q) == kw(s::USE) {
                q = self.names_of_use(q, end, &mut names);
            }
            if g.tok(q) == kw(s::MACRO) && g.tok(q + 1).kind() == k::IDENT {
                names.local.push(g.tok(q + 1).payload());
            }
            q += 1;
        }
        names
    }
    /// The `use` at `q`: returns where it ends. Imports in the body, also those behind a call, are not resolved before
    /// the items there are known. As if they were around it, for now.
    fn names_of_use(&mut self, mut q: u32, end: u32, names: &mut BodyNames) -> u32 {
        let (g, module) = (self.g, self.m.settled());
        let x = &mut self.hole().x;
        let before = x.uses.len();
        x.note_use(module, q + 1);
        // The modules stay: paths of the next ones may begin with them.
        let (mods, new): (Vec<_>, Vec<_>) = x.uses.split_off(before).into_iter().partition(NotedUse::is_module);
        x.uses.extend(mods);
        // What is in modules of other crates is known.
        let is_of_library = |noted: &&NotedUse| ModId::of(noted.def) < g.root.peek();
        let globs = new.iter().filter(|noted| noted.brings == Brings::All);
        names
            .libs
            .extend(globs.clone().filter(is_of_library).map(|noted| ModId::of(noted.def)));
        let has_globs = globs.clone().any(|noted| !is_of_library(&noted)) || g.mac.last.load(Relaxed);
        names.has_globs |= has_globs;
        while q < end && g.tok(q) != k::SEMI {
            if g.tok(q).kind() == k::IDENT {
                let sym = g.tok(q).payload();
                if has_globs || new.iter().any(|noted| noted.brings == Brings::Macro(sym)) {
                    names.local.push(sym);
                } else {
                    names.ahead.push(sym);
                }
            }
            q += 1;
        }
        names.local.extend(new.iter().filter_map(|noted| match noted.brings {
            Brings::Macro(name) => Some(name),
            _ => None,
        }));
        q
    }
    /// Is there a call at `q..end` of a macro that defines others, also one of which nobody would think that it makes
    /// items?
    #[cold]
    fn calls_definer(&mut self, q: u32, end: u32) -> bool {
        let g = self.g;
        let x = &self.hole().x;
        (q..end)
            .filter(|q| at_mac(g, *q) && called(g, *q) && g.tok(*q) != tok(k::MACID, s::MACRO_RULES))
            .any(|q| x.find(q).found.is_some_and(|m| m.defines()))
    }
    /// Does the expansion that is read import `sym`, before the item that ends at `q` or behind it? That is not
    /// resolved yet, and must not leave the call to the library's macro.
    #[cold]
    #[inline(never)]
    fn imports(&mut self, sym: u32, q: u32) -> bool {
        let g = self.g;
        let is_import = |p: &Piece| p.imports.iter().any(|i| i.name == sym);
        if self.done.iter().any(is_import) || is_import(&self.found) {
            return true;
        }
        let Some(rest) = &mut self.hole().now.rest else {
            return false;
        };
        let uses = rest.uses.get_or_insert_with(|| uses_behind(g, q, rest.end));
        uses.binary_search_by_key(&sym, |u| u.name).is_ok_and(|i| uses[i].last >= q)
    }
    /// Reads with `f` what ends at `end`: an expansion, or the file that a `mod x;` in one asks for. Tables lie between
    /// the text of files and of expansions, so `end` must be the end of the same text.
    pub fn within<R>(&mut self, end: u32, f: impl FnOnce(&mut Self) -> R) -> R {
        let rest = self.hole().now.rest.replace(Rest { end, uses: None });
        let r = f(self);
        self.hole().now.rest = rest;
        r
    }
}
