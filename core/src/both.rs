//! `-C borrowck=both`: where the lifetimes that the text says (lifetimes.rs) are others than those of the trees
//! (lay.rs). Only for tests, as long as there are two ways.
use super::{
    lay::{is_bound, regions_in},
    lifetimes::{self, slot, Ask, Fields, Head, Hides, Needs, Pat, Sig, Slot, BOUND, PERHAPS, STATIC},
    slots::Input,
    *,
};

impl Fx<'_> {
    fn ask_in_words(&self, a: &Ask) -> String {
        let g = self.g;
        let types: Vec<String> = a.types.iter().chain(&a.sugar).map(|t| self.tn(*t)).collect();
        format!("{}: {}<{}>", self.tn(a.who), g.name(g.traits[a.tr].name), types.join(", "))
    }
    #[cold]
    pub(super) fn compare_fields(&mut self, a: AdtId, old: Option<&Fields>) {
        let name = self.g.name(self.g.adts[a].name).to_string();
        let new = self.by_trees(self.g.adts[a].module, |fx| fx.known_fields(a)).flatten();
        let (Some(old), Some(new)) = (old, new.as_deref()) else {
            if old.is_some() || new.is_some() {
                eprintln!("BOTH fields gap {}: {name}", if new.is_none() { "new" } else { "old" });
            }
            return;
        };
        // Both number the lifetimes in the order of the list.
        let mut same = Same::default();
        for (i, (x, y)) in new.l.iter().zip(&old.l).enumerate() {
            same.bound.clear();
            if same.pat(x, y) {
                eprintln!("BOTH fields same: {name}");
            } else {
                eprintln!("BOTH fields differs: {name}: {i}: old {y:?} new {x:?}");
            }
        }
        let all = |x: &Fields| {
            let mut l = (x.outlives.clone(), x.types.clone(), x.said.clone(), x.said_types.clone());
            l.2.sort();
            l.2.dedup();
            l.3.sort();
            l.3.dedup();
            l
        };
        if new.n != old.n || new.at != old.at || new.l.len() != old.l.len() || all(new) != all(old) {
            eprintln!("BOTH fields follow differs: {name}: old {:?} new {:?}", all(old), all(new));
        }
    }
    #[cold]
    pub(super) fn compare_head(&mut self, im: TImplId, i: usize, old: &Head) {
        let name = self.name_of_impl(im);
        match self.laid_needs_there(i) {
            Err(gap) => eprintln!("BOTH head gap {gap}: {name}"),
            Ok(new) => {
                Same::default().head(&name, &new.head, old);
            }
        }
    }
    #[cold]
    pub(super) fn compare_needs(&mut self, im: TImplId, i: usize, old: &Needs) {
        let name = self.name_of_impl(im);
        let new = match self.laid_needs_there(i) {
            Ok(new) => new,
            Err(gap) => return eprintln!("BOTH head gap {gap}: {name}"),
        };
        // Where the heads differ the bounds are still compared, with the numbers that are the same.
        let mut same = Same::default();
        same.head(&name, &new.head, &old.head);
        let olds: Vec<&Ask> = old.asks.iter().chain(&old.whole).collect();
        same.asks(&name, new.asks.iter().chain(&new.whole).collect(), &olds, |a| self.ask_in_words(a));
        let all: Vec<u32> = (0..old.head.n).collect();
        self.compare_lives(&name, &same, (&new.outlives, &old.outlives), (&new.types, &old.types), &all);
    }
    fn compare_lives(
        &self,
        name: &str,
        same: &Same,
        (new, old): (&[(u32, u32)], &[(u32, u32)]),
        (new_types, old_types): (&[(Ty, u32)], &[(Ty, u32)]),
        there_is: &[u32],
    ) {
        for (a, b) in new {
            let (x, y) = (same.old(*a), same.old(*b));
            if *a != STATIC && x != y && !old.contains(&(x, y)) {
                eprintln!("BOTH outlives more: {name}: {x}: {y}");
            }
        }
        for (x, y) in old {
            let there = |p: &(u32, u32)| (same.old(p.0), same.old(p.1)) == (*x, *y);
            let known = |x: u32| x == STATIC || x >= BOUND || there_is.contains(&x);
            if *x != STATIC && x != y && known(*x) && known(*y & !PERHAPS) && !new.iter().any(there) {
                eprintln!("BOTH outlives less: {name}: {x}: {y}");
            }
        }
        for (t, b) in new_types {
            let y = same.old(*b);
            if !old_types.contains(&(*t, y)) {
                eprintln!("BOTH lasts more: {name}: {}: {y}", self.tn(*t));
            }
        }
        // The old reading numbers what the header leaves out twice: the second one is nowhere else.
        for (t, y) in old_types
            .iter()
            .filter(|x| x.0 != NONE && (x.1 & !PERHAPS == 0 || x.1 >= BOUND || there_is.contains(&(x.1 & !PERHAPS))))
        {
            if !new_types.iter().any(|p| (p.0, same.old(p.1)) == (*t, *y)) {
                eprintln!("BOTH lasts less: {name}: {}: {y}", self.tn(*t));
            }
        }
    }
    /// Is the signature of fn `f` that was read by its text, `old`, the same as the one from its trees?
    #[cold]
    pub(super) fn compare_sig(&mut self, f: FnId, old: &Sig) {
        let fun = &self.g.fns[f];
        if fun.derived() {
            // That of a tuple struct comes from its fields.
            return;
        }
        let name = self.g.name(fun.name).to_string();
        let new = guard(|| {
            let laid = self.by_trees(fun.module, |fx| fx.sig_by_trees(f));
            laid.unwrap_or(Err("not laid out"))
        });
        let new = match new {
            Ok(Ok(x)) => x,
            Ok(Err(gap)) => return eprintln!("BOTH gap {gap}: {name}"),
            Err(e) => return eprintln!("BOTH error {}: {name}", e.msg),
        };
        let mut same = Same::default();
        for (name, x) in &new.names {
            same.to.extend(old.names.iter().find(|y| y.0 == *name).map(|y| (*x, y.1)));
        }
        let pats = |x: &Sig| {
            let more = [&x.ret].into_iter().chain(&x.out).chain(&x.me);
            x.params.iter().chain(more).cloned().collect::<Vec<Pat>>()
        };
        let (news, olds) = (pats(&new), pats(old));
        let mut alike = |(a, b): (&Pat, &Pat)| {
            same.bound.clear();
            same.pat(a, b)
        };
        if news.len() == olds.len() && news.iter().zip(&olds).all(&mut alike) {
            eprintln!("BOTH same: {name}");
        } else {
            let l = |p: &[Pat]| p.iter().map(|p| p.l.clone()).collect::<Vec<_>>();
            let tys = |p: &[Pat]| {
                p.iter()
                    .flat_map(|p| &p.tys)
                    .map(|t| self.tn(*t))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let (a, b) = (tys(&olds), tys(&news));
            eprintln!("BOTH differs: {name}: old {:?} new {:?} with {a} new {b}", l(&olds), l(&news));
        }
        let ofs = |l: &[Pat]| l.iter().flat_map(|p| p.of.clone()).collect::<Vec<_>>();
        same.ofs(&name, "of", &ofs(&news), &ofs(&olds));
        same.ofs(&name, "whose", &new.of, &old.of);
        let asks = |x: &Sig| x.asks.iter().chain(&x.whole).cloned().collect::<Vec<Ask>>();
        same.asks(&name, asks(&new).iter().collect(), &asks(old).iter().collect::<Vec<_>>(), |a| self.ask_in_words(a));
        let mut there = regions_of_sig(old);
        there.extend(old.names.iter().map(|x| x.1));
        self.compare_lives(&name, &same, (&new.outlives, &old.outlives), (&new.types, &old.types), &there);
        let one = |x: &Option<Ask>| x.iter().cloned().collect::<Vec<Ask>>();
        let header = match (&one(&new.of_impl)[..], &one(&old.of_impl)[..]) {
            ([], []) => true,
            ([a], [b]) => same.ask(a, b),
            _ => false,
        };
        // As sets, in the old numbers.
        let set = |l: &[u32], same: &Same| {
            let mut l: Vec<u32> = l.iter().map(|x| same.old(*x)).collect();
            l.sort();
            l.dedup();
            l
        };
        let nobody = Same::default();
        let hides = |x: &Option<Hides>, same: &Same| {
            x.as_ref().map(|h| (h.all, h.uses, set(&h.may, same), set(&h.outlives, same)))
        };
        let late = |x: &Sig, same: &Same| {
            let there = regions_of_sig(x);
            let l: Vec<u32> = there.into_iter().filter(|i| x.late.get(*i as usize) == Some(&true)).collect();
            set(&l, same)
        };
        let left_out = |x: &Option<Input>, same: &Same| match x {
            Some(Input::Own(x)) => Some(same.old(x + 1)),
            Some(Input::Static) => Some(STATIC),
            _ => None,
        };
        let tell = |what: &str, a: String, b: String| {
            if a == b {
                eprintln!("BOTH {what} same: {name}");
            } else {
                eprintln!("BOTH {what} differs: {name}: old {a} new {b}");
            }
        };
        let says = |a: &Option<Ask>| {
            a.as_ref()
                .is_some_and(|a| !a.lifes.is_empty() || a.args.iter().any(|p| !p.l.is_empty()))
        };
        // `impl Iter for X<'a>`: the old reading goes on behind the `for` and takes what `X` is given for what `Iter`
        // is.
        let odd = |a: &Ask| a.types.len() as u32 + 1 != self.g.traits[a.tr].np;
        if old.of_impl.as_ref().is_some_and(odd) {
            eprintln!("BOTH header odd: {name}");
        } else if !header && (says(&new.of_impl) || says(&old.of_impl)) {
            eprintln!("BOTH header differs: {name}: old {:?} new {:?}", old.of_impl, new.of_impl);
        }
        tell("hides", format!("{:?}", hides(&old.hides, &nobody)), format!("{:?}", hides(&new.hides, &same)));
        tell("late", format!("{:?}", late(old, &nobody)), format!("{:?}", late(&new, &same)));
        tell(
            "left out",
            format!("{:?}", left_out(&old.left_out, &nobody)),
            format!("{:?}", left_out(&new.left_out, &same)),
        );
        let lasting = |x: &Sig, same: &Same| {
            let l = x.lasting.iter();
            let mut l: Vec<_> = l.map(|x| (x.0, set(&x.1, same), same.old(x.2))).collect();
            l.sort();
            l
        };
        tell("lasting", format!("{:?}", lasting(old, &nobody)), format!("{:?}", lasting(&new, &same)));
    }
}
/// The lifetimes in the types of a signature.
fn regions_of_sig(x: &Sig) -> Vec<u32> {
    let mut l: Vec<u32> = x
        .params
        .iter()
        .chain([&x.ret])
        .flat_map(regions_in)
        .filter(|x| *x < BOUND)
        .collect();
    l.sort();
    l.dedup();
    l
}
/// The numbers of one reading may be others than those of the other one, but one for one.
#[derive(Default)]
struct Same {
    to: Vec<(u32, u32)>,
    /// Of what is compared now.
    bound: Vec<(u32, u32)>,
}
impl Same {
    /// Says it, if it has a name.
    fn head(&mut self, name: &str, new: &Head, old: &Head) -> bool {
        let tell = |what: String| {
            if !name.is_empty() {
                eprintln!("BOTH head {what}");
            }
        };
        let lists = |l: &[Pat]| l.iter().map(|p| p.l.clone()).collect::<Vec<_>>();
        let args = new.args.len() == old.args.len() && new.args.iter().zip(&old.args).all(|(a, b)| self.pat(a, b));
        if !args || !self.regions(&new.lifes, &old.lifes) {
            let (a, b) = (lists(&old.args), lists(&new.args));
            tell(format!("differs: {name}: old {:?} {a:?} new {:?} {b:?}", old.lifes, new.lifes));
            return false;
        }
        tell(format!("same: {name}"));
        for (item, b) in &old.items {
            match new.items.iter().find(|x| x.0 == *item) {
                Some((_, a)) if self.pat(a, b) => tell(format!("item same: {name}")),
                x => tell(format!("item differs: {name}: old {:?} new {:?}", b.l, x.map(|x| &x.1.l))),
            }
        }
        true
    }
    /// What both say of projections.
    fn ofs(&mut self, name: &str, what: &str, new: &[lifetimes::Of], old: &[lifetimes::Of]) {
        for a in old {
            let is = new.iter().find(|b| b.ty == a.ty);
            let same = is.is_some_and(|b| {
                self.regions(&b.lifes, &a.lifes)
                    && b.args.len() == a.args.len()
                    && b.args.iter().zip(&a.args).all(|(x, y)| self.pat(x, y))
            });
            if same {
                eprintln!("BOTH {what} same: {name}");
            } else {
                eprintln!("BOTH {what} differs: {name}: old {a:?} new {is:?}");
            }
        }
        for b in new.iter().filter(|b| !old.iter().any(|a| a.ty == b.ty)) {
            eprintln!("BOTH {what} more: {name}: {b:?}");
        }
    }
    /// `tell`: the demand in words.
    fn asks(&mut self, name: &str, mut left: Vec<&Ask>, olds: &[&Ask], tell: impl Fn(&Ask) -> String) {
        for a in olds {
            let found = left.iter().position(|b| self.ask(b, a));
            let near = || left.iter().find(|b| b.who == a.who && b.tr == a.tr);
            match found {
                Some(i) => {
                    left.remove(i);
                    eprintln!("BOTH same ask: {name}");
                }
                None => eprintln!("BOTH ask differs: {name}: {}: old {a:?} new {:?}", tell(a), near()),
            }
        }
        for a in left {
            eprintln!("BOTH ask more: {name}: {}: {a:?}", tell(a));
        }
    }
    fn old(&self, x: u32) -> u32 {
        // `PERHAPS` stays beside the number.
        let (x, perhaps) = if x < BOUND { (x & !PERHAPS, x & PERHAPS) } else { (x, 0) };
        self.to.iter().find(|p| p.0 == x).map_or(x, |p| p.1) | perhaps
    }
    fn regions(&mut self, a: &[u32], b: &[u32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| self.region(*x, *y))
    }
    fn region(&mut self, x: u32, y: u32) -> bool {
        if x == STATIC || y == STATIC || x >= BOUND || y >= BOUND {
            // Those that a demand or a parameter binds have numbers.
            let known = self.bound.iter().find(|p| p.0 == x || p.1 == y).copied();
            return x == y && known.is_none()
                || is_bound(x)
                    && is_bound(y)
                    && (x == BOUND) == (y == BOUND)
                    && known.unwrap_or_else(|| {
                        self.bound.push((x, y));
                        (x, y)
                    }) == (x, y);
        }
        let known = self.to.iter().find(|p| p.0 == x || p.1 == y).copied();
        known.unwrap_or_else(|| {
            self.to.push((x, y));
            (x, y)
        }) == (x, y)
    }
    fn pat(&mut self, a: &Pat, b: &Pat) -> bool {
        a.l.len() == b.l.len()
            && a.l.iter().zip(&b.l).all(|(x, y)| match (slot(*x), slot(*y)) {
                (Slot::Region(x), Slot::Region(y)) => self.region(x, y),
                (Slot::Param(x), Slot::Param(y)) => x == y,
                (Slot::Proj(x), Slot::Proj(y)) => a.tys.get(x as usize) == b.tys.get(y as usize),
                _ => false,
            })
    }
    /// What did not fit leaves no trace.
    fn ask(&mut self, a: &Ask, b: &Ask) -> bool {
        let before = self.to.len();
        self.bound.clear();
        let r = a.who == b.who
            && a.tr == b.tr
            // The old reading leaves out what a constant is.
            && a.types.len() == b.types.len()
            && a.types.iter().zip(&b.types).all(|(x, y)| x == y || *y == t::UNIT)
            && a.sugar == b.sugar
            && self.regions(&a.lifes, &b.lifes)
            && self.regions(&a.own, &b.own)
            && a.args.len() == b.args.len()
            && a.args.iter().zip(&b.args).all(|(a, b)| self.pat(a, b))
            && a.items.len() == b.items.len()
            && a.items.iter().zip(&b.items).all(|(a, b)| a.0 == b.0 && self.pat(&a.1, &b.1));
        if !r {
            self.to.truncate(before);
        }
        r
    }
}
