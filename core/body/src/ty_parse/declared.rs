//! What a declaration says: signatures and bounds as they are written, with their lifetimes. rustc: `fn_sig`,
//! `explicit_predicates_of`.
//!
//! A bound may name an associated type that another one tells of, before or behind it: `T: Add<T::Rest>, T: Split`. So
//! what can't be read yet waits until the others are, and is an error only if nothing more is found.
use super::*;
use crate::items::ConstParam;
use derust_tokens::k;

/// What a declaration demands of its parameters.
#[derive(Clone, Default, Debug)]
pub struct Demands {
    /// `T: Trait`, `<T as Trait>::Item == U`, `T: 'a`, `'a: 'b`, each with a `for<..>` around it if it needs one.
    pub clauses: Vec<Ty>,
    /// What is said to be perhaps without a size: `?Sized`.
    pub relaxed: Vec<Ty>,
    /// Those of `clauses` that a bound says of an associated type of its trait: `T: Trait<Name: Bound>`. Said of the
    /// `Self` of a trait, they hold wherever that trait does.
    pub implied: Vec<Ty>,
    /// The type of which `use<..>` said last what it captures.
    captures: Option<Ty>,
}

/// Reads one declaration after the other.
pub struct Declarations<'w, W> {
    sol: Solver<'w, W>,
    tape: Tape,
    wrong: Vec<(Problem, u32)>,
    /// In the text that was begun last.
    told_placeholder: bool,
}
/// Where a declaration stands and what is around it.
pub struct Around<'a> {
    /// Where its names are looked up.
    pub scope: ScopeId,
    /// In an impl of a trait: that trait for its type, as it is written.
    pub own_trait: Option<(TraitId, Ty)>,
    /// The bounds of the impl or trait that it is in.
    pub known: &'a [Ty],
}
/// `Item<'a>=&'a T`, `B<T = Vec<u8>>= T`: what ends a list there and the `=` behind it become two tokens.
fn part_ends_of_lists(text: &mut Text) {
    let toks = &text.toks;
    if !toks
        .kinds(0..toks.len())
        .any(|kind| matches!(kind, Kind::Ge | Kind::ShrEq | Kind::PlusEq))
    {
        return;
    }
    let mut parted = Toks::default();
    // How many lists `<..>` are open, within each pair of brackets that is.
    let mut open = vec![0];
    for (at, tok) in toks.iter().enumerate() {
        let token = toks.token(at).expect("it is one of them");
        let lists = open.last_mut().expect("it never gets empty");
        match tok.kind {
            Kind::Lt => *lists += 1,
            Kind::Shl => *lists += 2,
            Kind::Gt => *lists -= 1,
            Kind::Shr => *lists -= 2,
            // `T: Clone += u8` in a list, too.
            Kind::Ge | Kind::ShrEq | Kind::PlusEq if *lists > 0 => {
                let (first, count) = match tok.kind {
                    Kind::Ge => (k::GT, 1),
                    Kind::ShrEq => (k::SHR, 2),
                    _ => (k::PLUS, 0),
                };
                *lists -= count;
                parted.push(first, tok.at, tok.mark);
                parted.push(k::EQ, tok.at, tok.mark);
                let first = parted.len() as u32 - 2;
                for (begins, _) in &mut text.scopes {
                    *begins += u32::from(*begins > first);
                }
                continue;
            }
            kind if kind.is_open() => open.push(0),
            kind if kind.is_close() && open.len() > 1 => _ = open.pop(),
            _ => {}
        }
        parted.push(token, tok.at, tok.mark)
    }
    text.toks = parted
}
impl<'w, W: Door> Declarations<'w, W> {
    pub fn new(door: &'w W) -> Self {
        let mut sol = Solver::new(door);
        sol.note(false);
        Declarations { sol, tape: Tape::default(), wrong: vec![], told_placeholder: false }
    }
    /// Takes the tokens of the next one.
    pub fn begin(&mut self, text: &mut Text) -> &Tape {
        self.tape.clear();
        self.told_placeholder = false;
        part_ends_of_lists(text);
        std::mem::swap(&mut self.tape.toks, &mut text.toks);
        std::mem::swap(&mut self.tape.expansions, &mut text.expansions);
        std::mem::swap(&mut self.tape.scopes, &mut text.scopes);
        self.tape.index(0);
        &self.tape
    }
    pub fn tape(&self) -> &Tape {
        &self.tape
    }
    /// The place among these tokens of the one that stands at `at` in the text, or their end. What macros have made
    /// among them stands elsewhere.
    pub fn place_of(&self, at: u32) -> usize {
        let place = self.tape.toks.iter().position(|tok| tok.at == at && tok.kind != Kind::End);
        place.unwrap_or(self.tape.toks.len() - 1)
    }
    /// What was wrong in what was read last, with its place in the text, where the reading went on.
    pub fn take_wrong(&mut self) -> Vec<(Problem, u32)> {
        std::mem::take(&mut self.wrong)
    }
    /// Reads from token `at` on. `Err`: what is wrong or missing, and where in the text. `goes_on`: see
    /// `TyParser::going_on`.
    pub fn read<T>(
        &mut self,
        around: &Around<'_>,
        at: usize,
        goes_on: bool,
        read: impl FnOnce(&mut TyParser<'_, 'w, W>) -> Res<T>,
    ) -> Result<T, (Problem, u32)> {
        self.sol.begin(around.scope, derust_traits::env::Envs::EMPTY, around.own_trait);
        let mut parser = TyParser::new(&mut self.sol, around.scope, &self.tape, at as u32).declaring(around.known);
        if goes_on {
            parser = parser.going_on()
        }
        let result = read(&mut parser);
        let at = parser.at.min(self.tape.toks.len().saturating_sub(2));
        self.wrong = std::mem::take(&mut self.sol.s.errors);
        // Of all in one item rustc tells once.
        let was_told = &mut self.told_placeholder;
        self.wrong
            .retain(|(wrong, _)| *wrong != Wrong::PlaceholderInItem.into() || !std::mem::replace(was_told, true));
        result.map_err(|problem| (problem, self.tape.toks.at(at)))
    }
}

/// The parameters in the list `<..>` that begins at token `at`, in the order in which they stand there, each with its
/// place in the text, and the place behind the list.
pub fn listed_params(tape: &Tape, at: usize) -> (Vec<(ParamKind, Symbol, u32)>, usize) {
    let mut params = Vec::new();
    // How many `<` are open within the list.
    let (mut at, mut depth, mut is_next) = (at + 1, 0, true);
    loop {
        let tok = tape.tok(at as u32);
        if tok.kind == Kind::Pound && is_next {
            at = tape.close(at as u32 + 1) as usize + 1;
            continue;
        }
        if std::mem::take(&mut is_next) {
            match tok.kind {
                Kind::Lifetime => params.push((ParamKind::Lifetime, tok.sym, tok.at)),
                Kind::Const => params.push((ParamKind::Const, tape.sym(at as u32 + 1), tok.at)),
                Kind::Ident => params.push((ParamKind::Type, tok.sym, tok.at)),
                _ => {}
            }
        }
        match tok.kind {
            Kind::Lt => depth += 1,
            Kind::Shl => depth += 2,
            Kind::Gt | Kind::Ge => depth -= 1,
            Kind::Shr | Kind::ShrEq => depth -= 2,
            Kind::Comma if depth == 0 => is_next = true,
            Kind::End => return (params, at),
            kind if kind.is_open() => at = tape.close(at as u32) as usize,
            _ => {}
        }
        at += 1;
        if depth < 0 {
            return (params, at);
        }
    }
}

/// A fn as its text says it.
pub struct Signed {
    /// A pointer to it, which binds the lifetimes that each call chooses.
    pub pointer: Ty,
    /// The names of these, `None` for those that are left out; the late ones that it does not name come last.
    pub names: Vec<Option<Symbol>>,
    /// What a lifetime is that the result leaves out, for the inside of the pointer.
    pub left_out: Option<Ty>,
    /// The same as in `Spot::is`.
    pub elided: Option<Ty>,
}

/// What stands on the left of a `:`.
#[derive(Clone, Copy)]
enum Subject {
    /// `Self`, or a parameter in the list where it is declared.
    Known(Ty),
    /// It is read at this token, within the `for<..>` before it.
    At(usize),
}
/// One bound of a list, that is still to be read at `at`.
#[derive(Clone)]
struct Due {
    subject: Subject,
    /// The lifetimes of the `for<..>` before the subject.
    names: Vec<Symbol>,
    at: usize,
    unsaid: Unsaid,
}

impl<W: Door> TyParser<'_, '_, W> {
    /// For a declaration: what it says stands as it is written, and what `T::Name` means is told by `known` bounds.
    pub fn declaring(self, known: &[Ty]) -> Self {
        TyParser { is_written: Some(0), in_declaration: true, assumed: known.to_vec(), ..self }
    }
    /// The bounds in the list `<..>` that begins at `list` and in the `where` at `where_`, and those on `Self` behind
    /// the `:` at `supers`.
    pub fn demands(&mut self, supers: Option<(Ty, usize)>, list: Option<usize>, where_: Option<usize>) -> Res<Demands> {
        let mut demands = Demands::default();
        let mut due = Vec::new();
        if let Some((me, at)) = supers {
            self.at = at;
            self.bounds_from_here(Subject::Known(me), &[], &mut due)
        }
        self.unsaid = Unsaid::WrongInBound;
        if let Some(at) = list {
            self.at = at;
            self.bounds_of_list(&mut demands, &mut due)?
        }
        if let Some(at) = where_ {
            self.at = at;
            self.expect(Kind::Where)?;
            self.bounds_of_where(&mut due)?
        }
        self.all_of(due, demands)
    }
    /// The bounds of a trait on `Self`: those behind the `:` at `supers`, and `where Self: ..`. rustc:
    /// `explicit_super_predicates_of`.
    fn bounds_on_self(&mut self, me: Ty, supers: Option<usize>, where_: Option<usize>) -> Res<Vec<Due>> {
        let mut due = Vec::new();
        if let Some(at) = supers {
            self.at = at;
            self.bounds_from_here(Subject::Known(me), &[], &mut due)
        }
        if let Some(at) = where_ {
            let first = due.len();
            self.at = at;
            self.expect(Kind::Where)?;
            self.bounds_of_where(&mut due)?;
            let toks = &self.tape.toks;
            let is_self = |one: &Due| match one.subject {
                Subject::Known(_) => true,
                Subject::At(at) => toks.kind(at) == Kind::SelfType && toks.kind(at + 1) == Kind::Colon,
            };
            let of_where = due.split_off(first);
            due.extend(of_where.into_iter().filter(is_self))
        }
        due.retain(|one| {
            let mut at = one.at;
            while matches!(self.tape.toks.kind(at), Kind::OpenParen) {
                at += 1
            }
            !matches!(self.tape.toks.kind(at), Kind::Lifetime | Kind::Question | Kind::Use)
        });
        Ok(due)
    }
    /// Only which traits a trait has above it. That hangs on nothing but names.
    pub fn traits_above(&mut self, me: Ty, supers: Option<usize>, where_: Option<usize>) -> Res<Vec<TraitId>> {
        let due = self.bounds_on_self(me, supers, where_)?;
        let mut found = Vec::new();
        for one in &due {
            match self.trait_above(one) {
                Ok(of) => found.push(of),
                Err(problem) => self.note(problem)?,
            }
        }
        Ok(found)
    }
    fn trait_above(&mut self, one: &Due) -> Res<TraitId> {
        (self.at, self.half) = (one.at, false);
        self.eat(Kind::OpenParen);
        self.modifiers();
        self.eat(Kind::Not);
        self.for_lifetimes()?;
        self.trait_named()
    }
    /// What bound `n` of these says, those that name no trait aside.
    pub fn bound_above(&mut self, me: Ty, supers: Option<usize>, where_: Option<usize>, n: usize) -> Res<Vec<Ty>> {
        let due = self.bounds_on_self(me, supers, where_)?;
        let mut demands = Demands::default();
        let named = due.iter().filter(|one| self.trait_above(one).is_ok()).nth(n);
        self.one_bound(named.expect("`traits_above` has counted it"), &mut demands)?;
        Ok(demands.clauses)
    }
    /// The types of the constants in the list `<..>` that begins at `list`, with the number of each.
    pub fn const_types(&mut self, list: usize) -> Res<Vec<ConstParam>> {
        let mut found = Vec::new();
        self.at = list;
        self.unsaid = Unsaid::WrongInBound;
        self.open_angle();
        while !self.at_close_angle() && self.peek() != Kind::End {
            if self.eat(Kind::Const) {
                let name = self.tape.toks.tok(self.at);
                self.at += 1;
                self.expect(Kind::Colon)?;
                let ty = self.ty()?;
                let Some(Def::ConstParam(number)) = self.ask(Space::Values, name) else {
                    return Err(Wrong::NoSuchName.into());
                };
                found.push(ConstParam { number, ty: self.sol.ty.a.terms.erase(ty) });
                if self.eat(Kind::Eq) {
                    self.at = self.end_of_constant(Unnamed::Argument)
                }
            } else {
                self.at += 1;
                while matches!(self.peek(), Kind::Colon | Kind::Plus | Kind::Eq) {
                    self.at += 1;
                    self.skip_one()
                }
            }
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        Ok(found)
    }
    /// What parameter `name` in this list is if it is left out: the type or constant behind its `=`.
    pub fn default_in(&mut self, list: usize, name: Symbol, of_const: Option<Ty>) -> Res<Option<Ty>> {
        self.unsaid = Unsaid::WrongInBound;
        self.at = list;
        self.open_angle();
        while !self.at_close_angle() && self.peek() != Kind::End {
            self.eat(Kind::Const);
            let is_it = self.peek() == Kind::Ident && self.tape.toks.sym(self.at) == name;
            self.at += 1;
            while matches!(self.peek(), Kind::Colon | Kind::Plus) {
                self.at += 1;
                // `T: Clone + = u8`
                if !matches!(self.peek(), Kind::Eq | Kind::Comma | Kind::Plus) && !self.at_close_angle() {
                    self.skip_one()
                }
            }
            if self.eat(Kind::Eq) {
                if is_it {
                    return match of_const {
                        Some(ty) => self.constant(Some(ty), Unnamed::Argument),
                        None => self.ty(),
                    }
                    .map(Some);
                }
                if self.peek() == Kind::OpenBrace {
                    self.at = self.tape.close(self.at as u32) as usize + 1
                } else {
                    self.skip_one()
                }
            }
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        Ok(None)
    }
    /// `const`, `[const]`
    fn modifiers(&mut self) {
        self.eat(Kind::Const);
        if self.peek() == Kind::OpenBracket && self.peek_at(1) == Kind::Const {
            self.at += 3
        }
    }
    /// The bounds that can be read before it is known what `Self` is.
    pub fn demands_so_far(&mut self, list: Option<usize>, where_: Option<usize>) -> Res<Vec<Ty>> {
        let (mut demands, mut due) = (Demands::default(), Vec::new());
        if let Some(at) = list {
            self.at = at;
            self.bounds_of_list(&mut demands, &mut due)?
        }
        if let Some(at) = where_ {
            self.at = at;
            self.expect(Kind::Where)?;
            self.bounds_of_where(&mut due)?
        }
        let mut found = Vec::new();
        let goes_on = std::mem::take(&mut self.goes_on);
        for _ in 0..due.len() {
            let before = found.len();
            due.retain(|one| {
                let mut new = Demands::default();
                let is_read = self.one_bound(one, &mut new).is_ok();
                if is_read {
                    self.assumed.extend_from_slice(&new.clauses);
                    found.append(&mut new.clauses)
                }
                !is_read
            });
            if found.len() == before {
                break;
            }
        }
        self.goes_on = goes_on;
        Ok(found)
    }
    fn all_of(&mut self, mut due: Vec<Due>, mut demands: Demands) -> Res<Demands> {
        // One that can't be read now may be told by the others.
        let goes_on = std::mem::take(&mut self.goes_on);
        while !due.is_empty() {
            let mut waiting = Vec::new();
            let mut why = None;
            let count = due.len();
            for one in due {
                let before = demands.clauses.len();
                let impls = self.impls.len();
                match self.one_bound(&one, &mut demands) {
                    Ok(()) => self.assumed.extend_from_slice(&demands.clauses[before..]),
                    Err(problem) => {
                        demands.clauses.truncate(before);
                        self.impls.truncate(impls);
                        why.get_or_insert((problem, self.at));
                        waiting.push(one)
                    }
                }
            }
            match why {
                Some((problem, at)) if waiting.len() == count => {
                    self.goes_on = goes_on;
                    if !goes_on {
                        self.at = at;
                        return Err(problem);
                    }
                    for one in waiting {
                        if let Err(problem) = self.one_bound(&one, &mut demands) {
                            self.note(problem)?
                        }
                    }
                    return Ok(demands);
                }
                _ => due = waiting,
            }
        }
        self.goes_on = goes_on;
        Ok(demands)
    }
    /// `<'a: 'b, T: A + B = C, const N: usize = 1>`
    fn bounds_of_list(&mut self, demands: &mut Demands, due: &mut Vec<Due>) -> Res<()> {
        if !self.open_angle() {
            return Err(self.unexpected());
        }
        while !self.at_close_angle() {
            if self.eat(Kind::Const) {
                let name = self.tape.toks.tok(self.at);
                self.at += 1;
                self.expect(Kind::Colon)?;
                if self.peek() == Kind::SelfType {
                    return Err(Wrong::SelfInConstParam.into());
                }
                let ty = self.ty()?;
                let Some(Def::ConstParam(n)) = self.ask(Space::Values, name) else {
                    return Err(Wrong::NoSuchName.into());
                };
                let param = self.sol.ty.mk(TermKind::Param(n), &[]);
                demands.clauses.push(self.sol.ty.mk(TermKind::ConstHasType, &[param, ty]));
                if self.eat(Kind::Eq) {
                    self.at = self.end_of_constant(Unnamed::Argument)
                }
            } else {
                let subject = if self.peek() == Kind::Lifetime {
                    self.lifetime()
                } else {
                    let name = self.tape.toks.tok(self.at);
                    self.expect(Kind::Ident)?;
                    let Some(Def::Param(n)) = self.ask(Space::Types, name) else {
                        return Err(Wrong::NoSuchName.into());
                    };
                    self.sol.ty.mk(TermKind::Param(n), &[])
                };
                if self.eat(Kind::Colon) {
                    self.bounds_from_here(Subject::Known(subject), &[], due)
                }
                if self.eat(Kind::Eq) {
                    self.skip_one()
                }
            }
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.close_angle()
    }
    /// `for<'a> T: A<'a> + B, 'a: 'b`
    fn bounds_of_where(&mut self, due: &mut Vec<Due>) -> Res<()> {
        while !matches!(self.peek(), Kind::OpenBrace | Kind::Semi | Kind::Eq | Kind::End) {
            let names = self.for_lifetimes()?;
            let subject = self.at;
            self.at = if self.peek() == Kind::Lifetime {
                self.at + 1
            } else {
                self.tape.type_end(self.at as u32) as usize
            };
            self.expect(Kind::Colon)?;
            let count = due.len();
            self.bounds_from_here(Subject::At(subject), &names, due);
            // `where &str:,`
            if due.len() == count {
                due.push(Due { subject: Subject::At(subject), names, at: self.at, unsaid: self.unsaid })
            }
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        Ok(())
    }
    /// Notes where each bound of the list here begins, and goes behind it.
    fn bounds_from_here(&mut self, subject: Subject, names: &[Symbol], due: &mut Vec<Due>) {
        while !matches!(self.peek(), Kind::Comma | Kind::Eq | Kind::OpenBrace | Kind::Semi | Kind::Where | Kind::End)
            && !self.at_close_angle()
        {
            due.push(Due { subject, names: names.to_vec(), at: self.at, unsaid: self.unsaid });
            self.skip_one();
            if !self.eat(Kind::Plus) {
                break;
            }
        }
    }
    /// Goes behind what begins here, a bound or a type in a list: to the next `,`, `+` or `=`, or to the end of all.
    pub(super) fn skip_one(&mut self) {
        let mut depth = 0;
        loop {
            let (more, less) = match self.peek() {
                Kind::Lt => (1, 0),
                Kind::Shl => (2 - i32::from(self.half), 0),
                Kind::Gt => (0, 1),
                Kind::Shr => (0, 2 - i32::from(self.half)),
                Kind::Comma | Kind::Plus | Kind::Eq | Kind::OpenBrace | Kind::Semi | Kind::Where if depth == 0 => {
                    return;
                }
                Kind::End => return,
                kind if kind.is_close() => return,
                kind if kind.is_open() => {
                    self.at = self.tape.close(self.at as u32) as usize;
                    (0, 0)
                }
                _ => (0, 0),
            };
            if less > depth {
                // The end of the list around it, which may be the second half of `>>`.
                self.half |= depth == 1;
                return;
            }
            depth += more - less;
            self.half = false;
            self.at += 1;
        }
    }

    /// `<'a, T>` behind a `use`: all parameters but lifetimes have to be there.
    fn captured(&mut self, subject: Subject) -> Res<()> {
        self.expect(Kind::Lt)?;
        let (mut names, mut params) = (Vec::new(), Vec::new());
        while !self.at_close_angle() && self.peek() != Kind::End {
            let tok = self.tape.toks.tok(self.at);
            if matches!(tok.kind, Kind::Ident | Kind::Lifetime) {
                if names.contains(&tok.sym) {
                    return Err(Wrong::CapturedNameTwice.into());
                }
                names.push(tok.sym)
            }
            if tok.kind == Kind::Lifetime {
                match self.sol.door.text(tok.sym) {
                    "'static" => self.wrong_lifetime(OfLifetime::CapturesStatic, self.at),
                    "'_" => {
                        self.nobody_says(self.at, false);
                        self.spot(self.at, Way::Elided, self.sol.ty.plain.erased)
                    }
                    _ if self.declared_lifetime(tok.sym).is_none() => {
                        self.wrong_lifetime(OfLifetime::NotDeclared(tok.sym), self.at)
                    }
                    _ => {}
                }
            }
            if matches!(tok.kind, Kind::Ident | Kind::SelfType) {
                match self.ask(Space::Types, tok).or_else(|| self.ask(Space::Values, tok)) {
                    Some(Def::Param(n) | Def::ConstParam(n)) => params.push(n),
                    Some(Def::Type(ty)) => {
                        if let TermKind::Param(n) = self.sol.ty.a.terms.kind(ty.erased) {
                            params.push(n)
                        }
                    }
                    Some(_) => {}
                    None => return Err(Wrong::NoSuchCaptured.into()),
                }
            }
            self.at += 1
        }
        if let Subject::Known(ty) = subject
            && let TermKind::Opaque(_) = self.sol.ty.a.terms.kind(ty)
        {
            let terms = &self.sol.ty.a.terms;
            let is_left_out = |of: &Ty| matches!(terms.kind(*of), TermKind::Param(n) if !params.contains(&n));
            if terms.children(ty).iter().any(is_left_out) {
                return Err(Wrong::CapturesLeaveOut.into());
            }
        }
        Ok(())
    }
    /// Reads one bound, for which it goes to its place.
    fn one_bound(&mut self, due: &Due, demands: &mut Demands) -> Res<()> {
        self.half = false;
        self.binders.clear();
        self.at = due.at;
        self.unsaid = due.unsaid;
        let paren = self.eat(Kind::OpenParen);
        // `T: ?Sized`, `T: const A`, `T: [const] A`
        let is_relaxed = self.eat(Kind::Question);
        self.modifiers();
        if self.peek() == Kind::Use {
            if paren {
                return Err(Wrong::CapturesInParentheses.into());
            }
            if let Subject::Known(ty) = due.subject
                && matches!(self.sol.ty.a.terms.kind(ty), TermKind::Param(_))
            {
                return Err(Wrong::CapturesInArgument.into());
            }
            self.at += 1;
            self.captured(due.subject)?;
            // What an opaque type captures is no demand. A bound that failed is read once more.
            if let Subject::Known(ty) = due.subject
                && demands.captures.replace(ty) == Some(ty)
            {
                return Err(Wrong::CapturesTwice.into());
            }
            return Ok(());
        }
        let is_negative = self.eat(Kind::Not);
        if is_negative && !self.sol.door.has_named_feature(self.scope, "negative_bounds") {
            return Err(Wrong::NegativeBound.into());
        }
        let of_lifetime = self.peek() == Kind::Lifetime;
        let mut names = due.names.clone();
        if !of_lifetime {
            let second = self.at;
            let own = self.for_lifetimes()?;
            if !names.is_empty() && !own.is_empty() {
                self.wrong_lifetime(OfLifetime::ForInFor, second)
            }
            names.extend(own);
            // `for<'a> [const] Fn(&'a T)`
            self.modifiers()
        }
        // Both `for<..>`, that of the predicate and that of the bound, are one, as with rustc.
        self.binders.push(Binder::new(names));
        let subject = self.subject(due.subject)?;
        if matches!(self.peek(), Kind::Comma | Kind::OpenBrace | Kind::Semi | Kind::Eq | Kind::End) {
            return Ok(());
        }
        if of_lifetime {
            let shorter = self.lifetime();
            // `'a: 'b 'c: 'd`
            if self.peek() == Kind::Lifetime {
                return Err(Wrong::Syntax.into());
            }
            let is_lifetime = self.sol.ty.a.terms.kind(subject).is_lifetime();
            let kind = if is_lifetime {
                TermKind::Outlives
            } else {
                TermKind::TypeOutlives
            };
            let goal = self.sol.ty.mk(kind, &[subject, shorter]);
            demands.clauses.push(self.in_for(goal));
            return Ok(());
        }
        if is_relaxed {
            if demands.relaxed.contains(&subject) {
                self.at = due.at;
                return Err(Wrong::RelaxedTwice.into());
            }
            demands.relaxed.push(subject);
            return Ok(());
        }
        let first = demands.clauses.len();
        let of_items = self.trait_bound(subject, is_negative, &mut demands.clauses)?;
        for goal in &mut demands.clauses[first..] {
            *goal = self.in_for(*goal)
        }
        demands.implied.extend_from_slice(&demands.clauses[of_items..]);
        if paren {
            self.expect(Kind::CloseParen)?
        }
        Ok(())
    }
    /// The subject of a bound; the cursor stays.
    fn subject(&mut self, subject: Subject) -> Res<Ty> {
        match subject {
            Subject::Known(ty) => Ok(ty),
            Subject::At(at) => {
                let here = std::mem::replace(&mut self.at, at);
                let half = std::mem::take(&mut self.half);
                let ty = if self.peek() == Kind::Lifetime {
                    self.lifetime()
                } else {
                    let ty = self.ty()?;
                    self.expect(Kind::Colon)?;
                    ty
                };
                (self.at, self.half) = (here, half);
                Ok(ty)
            }
        }
    }
    /// `Trait<A, Name = B, Other: Bound>` on `subject`: the goals, still without their `for<..>`. Returns where in
    /// `out` those begin that `Other: Bound` gives.
    fn trait_bound(&mut self, subject: Ty, is_negative: bool, out: &mut Vec<Ty>) -> Res<usize> {
        let (of, args, assocs) = self.trait_ref(Some(subject))?;
        let kind = if is_negative {
            TermKind::NotTrait(of)
        } else {
            TermKind::Trait(of)
        };
        out.push(self.sol.ty.mk(kind, &args));
        for (assoc, args, is) in assocs {
            let named = self.sol.ty.mk(TermKind::Assoc(assoc), &args);
            out.push(self.sol.ty.mk(TermKind::Equal, &[named, is]))
        }
        let of_items = out.len();
        // `R: Try<Residual: Residual<R::Output>>` names an item by what was just read.
        let known = self.assumed.len();
        self.assumed.extend_from_slice(out);
        for (assoc, args, at) in std::mem::take(&mut self.of_assocs) {
            // `Trait<Name: A + B>`
            let named = self.sol.ty.mk(TermKind::Assoc(assoc), &args);
            let (here, half) = (self.at, self.half);
            (self.at, self.half) = (at, false);
            // `Iterator<Item: >`
            while self.may_begin_bound() || matches!(self.peek(), Kind::Question | Kind::Const | Kind::OpenBracket) {
                self.modifiers();
                let names = self.for_lifetimes()?;
                let binder = self.binders.last_mut().expect("a bound has one");
                let first = binder.names.len();
                binder.names.extend(names);
                if self.peek() == Kind::Lifetime {
                    let shorter = self.lifetime();
                    out.push(self.sol.ty.mk(TermKind::TypeOutlives, &[named, shorter]))
                } else if self.eat(Kind::Question) {
                    self.skip_one()
                } else {
                    self.trait_bound(named, false, out)?;
                }
                // They are those of this bound alone: the next one may have the same names.
                let binder = self.binders.last_mut().expect("a bound has one");
                binder.names[first..].fill(NAMELESS);
                if !self.eat(Kind::Plus) || !self.may_begin_bound() && self.peek() != Kind::Question {
                    break;
                }
            }
            (self.at, self.half) = (here, half);
        }
        self.assumed.truncate(known);
        Ok(of_items)
    }
    /// `impl A + B` in a declaration: a parameter without a name if it stands in those of a fn, else what the door
    /// says.
    pub(super) fn impl_trait(&mut self) -> Res<Ty> {
        let at = self.tape.toks.at(self.at);
        let Some(is) = self.sol.door.impl_trait(self.scope, at) else {
            return Err(if self.sol.door.names_opaque_types() {
                Missing::ImplTrait.into()
            } else {
                Wrong::ImplNotAllowed.into()
            });
        };
        let start = self.at;
        self.at += 1;
        self.impls.push((is, self.at));
        loop {
            self.skip_one();
            if !self.eat(Kind::Plus) {
                break;
            }
        }
        // What is wrong in it was told.
        if self.captures(start) {
            self.impls.pop();
        }
        Ok(is)
    }
    /// The `impl Trait` from `start` to here may not name a lifetime of a `for<..>` or a `Fn(..)` around it, nor capture
    /// all that there are.
    fn captures(&mut self, start: usize) -> bool {
        let is_open = |binder: &&Binder| binder.of != BinderOf::Item && !binder.names.is_empty();
        let Some(outer) = self.binders.iter().rfind(is_open) else { return false };
        let toks = &self.tape.toks;
        let has = |kind: Kind| toks.kinds(start..self.at).any(|other| other == kind);
        let named = toks.range(start..self.at).any(|tok| {
            tok.kind == Kind::Lifetime
                && self.binders.iter().filter(is_open).any(|binder| match self.sol.door.text(tok.sym) {
                    // Within it `'_` may belong to another `Fn(..) -> ..`.
                    "'_" => binder.names.contains(&NAMELESS) && !has(Kind::Arrow),
                    _ => binder.names.contains(&tok.sym),
                })
        });
        let captures_all = self.captures_all || self.sol.door.edition_at(toks.at(start)) >= 2024;
        let is_wrong = named || captures_all && !has(Kind::Use);
        if is_wrong {
            let is_of_object = outer.of == BinderOf::Object;
            self.wrong_lifetime(
                if is_of_object { OfLifetime::CapturedFromObject } else { OfLifetime::CapturedFromImpl },
                start,
            )
        }
        is_wrong
    }
    /// The type of an alias.
    pub fn type_of_alias(&mut self) -> Res<Ty> {
        self.captures_all = true;
        self.ty()
    }
    /// The bounds of each `impl Trait` that `signature` has met, also of those within such bounds: of `parameters`
    /// without a name, or of opaque types.
    pub fn demands_of_unnamed(&mut self, parameters: bool) -> Res<Demands> {
        let mut demands = Demands::default();
        self.in_result = !parameters;
        let around = self.unsaid;
        loop {
            let is_param = |ty: Ty, sol: &Solver<W>| matches!(sol.ty.a.terms.kind(ty), TermKind::Param(_));
            let next = self.impls.iter().position(|(is, _)| is_param(*is, self.sol) == parameters);
            let Some((is, at)) = next.map(|n| self.impls.remove(n)) else {
                return Ok(demands);
            };
            self.at = at;
            let mut due = Vec::new();
            self.unsaid = if parameters { Unsaid::WrongInArgument } else { around };
            self.bounds_from_here(Subject::Known(is), &[], &mut due);
            demands = self.all_of(due, demands)?;
            self.unsaid = around
        }
    }
    /// `ty::name` by the bounds that are known by now, in which lifetimes are as they are written.
    pub(super) fn assoc_assumed(&mut self, ty: Ty, name: Symbol) -> Option<(AssocId, Tys)> {
        if let Some(found) = self.assoc_of_impl(ty, name).filter(|_| self.is_self_of_impl(ty, name)) {
            return Some(found);
        }
        let may_be_several = matches!(self.kind(ty), TyKind::Param(_));
        let own = self.sol.own_trait.map(|(_, goal)| goal);
        let mut goals: Vec<Ty> = self.assumed.iter().copied().chain(own).collect();
        // That of the type, and those of the types that it is of: `type A: Tr<B: X>` says something of `T::A::B`.
        let mut of = ty;
        while matches!(self.sol.ty.a.terms.kind(of), TermKind::Assoc(_) | TermKind::Opaque(_)) {
            let args = self.sol.ty.a.terms.children(of).to_vec();
            let mut said = Vec::new();
            self.sol.door.said_of(of, &mut said);
            for fact in said {
                let fact = Scheme { erased: fact.written, ..fact };
                goals.push(self.sol.ty.a.instantiate(fact, &args))
            }
            match args.first() {
                Some(outer) => of = *outer,
                None => break,
            }
        }
        let mut found = None;
        for goal in goals {
            let ts = &self.sol.ty.a.terms;
            let TermKind::Trait(of) = ts.kind(ts.inside_for(goal)) else {
                continue;
            };
            let args = ts.children(ts.inside_for(goal)).to_vec();
            if args[0] != ty {
                continue;
            }
            let Some((assoc, pattern)) = self.sol.door.assoc_named(of, name) else {
                continue;
            };
            match found {
                // `impl<I: Iterator> IntoIterator for I`: there `I::Item` is that of the bound.
                Some((first, _)) if first != assoc && may_be_several && Some(goal) != own => {
                    let at = self.tape.toks.at(self.at);
                    self.sol.error(Wrong::AssocOfSeveral, at);
                    break;
                }
                Some(_) => continue,
                None => {}
            }
            let args = self.sol.ty.make_list(&args);
            if self.sol.door.trait_of(assoc) == Some(of) {
                found = Some((assoc, args));
                continue;
            }
            let goal = self.sol.plain_inst(pattern, args);
            found = Some((assoc, self.sol.ty.kids(goal)))
        }
        found
    }
    /// The goal with a `for<..>` of the lifetimes that it names, counted in their order in it.
    fn in_for(&mut self, goal: Ty) -> Ty {
        let mut goals = [goal];
        match counted(self.sol.ty.a.terms.in_order(&mut goals)) {
            0 => goals[0],
            count => self.sol.ty.mk(TermKind::ForAll(count), &goals),
        }
    }

    /// See `TyParser::shows_lifetimes`, of an `async fn` that is read now.
    pub fn shows_lifetimes(&mut self, shows: bool) {
        self.shows_lifetimes = shows
    }
    /// The type of a constant or static; `is_of_item`: of a trait or an impl.
    pub fn type_of_const(&mut self, is_of_item: bool) -> Res<Ty> {
        (self.unsaid, self.shows_lifetimes) = (Unsaid::Known, is_of_item);
        self.ty()
    }
    /// Behind the last type of a header there is nothing, but for a `where`.
    pub fn end_of_header(&mut self) -> Res<()> {
        match self.peek() {
            Kind::End | Kind::Where => Ok(()),
            _ => Err(Wrong::Syntax.into()),
        }
    }
    /// The type of an impl without a trait. Each lifetime that is left out in a header is bound by a binder around all
    /// of it, and the caller gives it a name. How many there are comes with it.
    pub fn header_type(&mut self) -> Res<(Ty, u16)> {
        self.binders.push(Binder { of: BinderOf::Item, elides: Elides::New, ..Binder::new(Vec::new()) });
        self.shows_lifetimes = true;
        let ty = self.ty()?;
        // `T::Name`, for which no bound is known yet.
        if self.peek() == Kind::PathSep {
            return Err(Wrong::NoSuchAssocType.into());
        }
        counts_as_binder(&self.binders[0].names)?;
        Ok((ty, counted(self.binders[0].names.clone())))
    }
    /// The type of an impl of a trait, which is next, and the goal that the impl proves; the trait stands at `at`. The
    /// lifetimes that are left out count in the order of the text, in which the trait comes first.
    pub fn header_of_trait(&mut self, at: usize) -> Res<(Ty, (TraitId, Ty), u16)> {
        let (me, of_me) = self.header_type()?;
        self.at = at;
        let is_negative = self.eat(Kind::Not);
        if self.peek() == Kind::Const || self.peek() == Kind::OpenBracket {
            self.at = at + 1
        }
        self.of_header = Some(me);
        let read = self.trait_ref(Some(me));
        self.of_header = None;
        let (of, args, _) = read?;
        let kind = if is_negative {
            TermKind::NotTrait(of)
        } else {
            TermKind::Trait(of)
        };
        let goal = self.sol.ty.mk(kind, &args);
        counts_as_binder(&self.binders[0].names)?;
        let count = counted(self.binders[0].names.clone());
        let of_trait = count - of_me;
        let place = |n: u16| if n < of_me { of_trait + n } else { n - of_me };
        let with: Vec<Ty> = (0..count).map(|n| self.sol.ty.mk(TermKind::Bound(0, place(n)), &[])).collect();
        let ts = &mut self.sol.ty.a.terms;
        Ok((ts.open(me, &with), (of, ts.open(goal, &with)), count))
    }

    /// A fn from its `(` on, as a pointer to it. `late`: the lifetimes of its own list that each call may choose anew,
    /// see `late_lifetimes`. `me`: `Self`.
    /// With the names of all lifetimes that it binds, `None` for those that are left out; the `late` ones that
    /// it does not name come last.
    pub fn signature(&mut self, header: FnHeader, late: Vec<Symbol>, me: Option<Ty>) -> Res<Signed> {
        counts_as_binder(&late)?;
        self.binders.clear();
        (self.spots, self.in_result) = (Some(Vec::new()), false);
        self.binders.push(Binder { of: BinderOf::Item, elides: Elides::New, ..Binder::new(late.clone()) });
        self.expect(Kind::OpenParen)?;
        let mut tys = Vec::new();
        // What is left out in the result is the lifetime with which `self` is lent, if it is lent once.
        let mut of_self = None;
        let mut in_self = (vec![], vec![]);
        let mut header = header;
        while self.peek() != Kind::CloseParen {
            if self.eat(Kind::DotDotDot) {
                header.variadic = true;
                self.eat(Kind::Comma);
                break;
            }
            self.binders[0].end_of_param();
            let from = self.at;
            let ty = match me.filter(|_| tys.is_empty()) {
                Some(me) => self.receiver(me)?,
                None => None,
            };
            match ty {
                Some(ty) => {
                    // What the result leaves out is what lends `Self`, whatever other lifetimes there are in it.
                    if self.names_self(from, me) {
                        of_self = me.and_then(|me| self.lends(ty, me))
                    }
                    let binder = &mut self.binders[0];
                    in_self = (std::mem::take(&mut binder.inputs), std::mem::take(&mut binder.named));
                    tys.push(ty)
                }
                None => {
                    self.behind_pattern();
                    if self.eat(Kind::DotDotDot) {
                        header.variadic = true;
                        self.eat(Kind::Comma);
                        break;
                    }
                    tys.push(self.ty()?)
                }
            }
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.expect(Kind::CloseParen)?;
        self.shows_lifetimes = false;
        self.binders[0].end_of_param();
        // Nobody else has one, so it is what the receiver has.
        if self.binders[0].before.0 == 0 {
            (self.binders[0].inputs, self.binders[0].named) = in_self
        }
        self.binders[0].end_of_params();
        if let Some(of_self) = of_self {
            if let Elides::Input(None) = of_self {
                (self.binders[0].inputs, self.binders[0].named) = (vec![], vec![])
            }
            self.binders[0].elides = of_self
        }
        self.in_result = true;
        tys.push(self.result()?);
        let binder = self.binders.pop().expect("it was pushed");
        let order = match self.sol.door.binds_lifetimes() {
            true => self.sol.ty.a.terms.in_order(&mut tys),
            false => vec![],
        };
        let mut names: Vec<Option<Symbol>> = order.iter().map(|n| late.get(*n as usize).copied()).collect();
        names.extend(
            (0..)
                .zip(&late)
                .filter(|(n, _)| !order.contains(n))
                .map(|(_, name)| Some(*name)),
        );
        let left_out = match (binder.elides, &binder.inputs[..], &binder.named[..]) {
            (Elides::Input(Some(which)), ..) => {
                let place = order.iter().position(|n| *n == which);
                place.map(|n| self.sol.ty.mk(TermKind::Bound(0, u16::try_from(n).expect("it is one of the binder")), &[]))
            }
            (Elides::Input(None), [], [only]) => Some(*only),
            (Elides::SelfLent(lifetime), ..) => Some(lifetime),
            _ => None,
        };
        let elided = match (binder.elides, &binder.inputs[..], &binder.named[..]) {
            (Elides::Input(Some(which)), ..) => Some(self.sol.ty.mk(TermKind::Bound(0, which), &[])),
            _ => left_out,
        };
        // What the bounds of an opaque type in the result leave out is the same.
        if left_out.is_some() {
            self.unsaid = Unsaid::Known
        }
        let pointer = self.sol.ty.mk(TermKind::FnPointer(header, counted(order)), &tys);
        Ok(Signed { pointer, names, left_out, elided })
    }
    /// How the lifetimes are written in the signature, with the bounds of each `impl Trait` in it.
    pub fn take_spots(&mut self) -> Vec<Spot> {
        self.spots.take().unwrap_or_default()
    }
    /// `self`, `&'a mut self`, `mut self: Rc<Self>`, if the first parameter is one of these.
    fn receiver(&mut self, me: Ty) -> Res<Option<Ty>> {
        let from = self.at;
        let is_lent = self.eat(Kind::And);
        let lifetime = is_lent.then(|| {
            if self.peek() == Kind::Lifetime {
                Some(self.at)
            } else {
                None
            }
        });
        if lifetime.flatten().is_some() {
            self.at += 1
        }
        let mutable = self.eat(Kind::Mut);
        if !self.eat(Kind::SelfValue) || self.peek() == Kind::PathSep {
            if let Some(at) = lifetime.flatten() {
                self.wrong_lifetime(OfLifetime::InPattern(self.tape.toks.sym(at)), at)
            }
            self.at = from;
            return Ok(None);
        }
        let behind = self.at;
        if is_lent {
            self.at = lifetime.flatten().unwrap_or(behind);
            let lifetime = self.lifetime();
            self.at = behind;
            return Ok(Some(self.sol.ty.mk(TermKind::Ref(mutability(mutable)), &[lifetime, me])));
        }
        if self.eat(Kind::Colon) {
            return self.ty().map(Some);
        }
        Ok(Some(me))
    }
    /// The lifetime of the references in the type of a receiver that have `Self` behind them, as in `&Rc<Self>`: if there
    /// are several, nobody can tell.
    fn lends(&self, ty: Ty, me: Ty) -> Option<Elides> {
        let ts = &self.sol.ty.a.terms;
        let mut found = vec![];
        ts.visit(ty, &mut |part| {
            if part != me && matches!(ts.kind(part), TermKind::Ref(_)) {
                let mut has_me = false;
                ts.visit(ts.child(part, 1), &mut |inner| {
                    has_me |= inner == me;
                    !has_me
                });
                if has_me {
                    found.push(ts.child(part, 0))
                }
            }
            part != me
        });
        found.dedup();
        match found[..] {
            [only] => Some(match ts.kind(only) {
                TermKind::Bound(_, which) => Elides::Input(Some(which)),
                _ => Elides::SelfLent(only),
            }),
            [] => None,
            _ => Some(Elides::Input(None)),
        }
    }
    /// Whether the receiver that begins at this token has its type by the name `Self`, or by that of the type itself.
    fn names_self(&mut self, from: usize, me: Option<Ty>) -> bool {
        let tape = self.tape;
        let Some(colon) = (from..self.at).find(|at| tape.toks.kind(*at) == Kind::Colon) else {
            return true;
        };
        let adt = me.and_then(|me| match self.sol.ty.a.terms.kind(me) {
            TermKind::Adt(id) => Some(id),
            _ => None,
        });
        // Of a type without a name of its own nobody can tell.
        let Some(adt) = adt else { return true };
        // Only what the names lead to is asked, not the row of the type: whoever reads that may wait for this very fn.
        tape.toks.range(colon..self.at).any(|tok| match tok.kind {
            Kind::SelfType => true,
            Kind::Ident => {
                let scope = self.tape.scope_of(tok.mark);
                let from = scope.unwrap_or(self.scope);
                matches!(self.sol.door.name(from, Space::Types, tok.sym), Some(Def::Adt(id)) if id == adt)
            }
            _ => false,
        })
    }
    /// Goes behind the pattern of a parameter and its `:`. Before 2018 a trait could leave out both.
    fn behind_pattern(&mut self) {
        let mut at = self.at as u32;
        loop {
            at = match self.tape.kind(at) {
                Kind::Colon => {
                    self.at = at as usize + 1;
                    return;
                }
                Kind::Comma | Kind::CloseParen | Kind::End => return,
                Kind::Lt => self.tape.angle_end(at),
                kind if kind.is_open() => self.tape.close(at) + 1,
                _ => at + 1,
            }
        }
    }
    /// Of the lifetimes in the list `<..>` of a fn, those that each call may choose: they stand in no bound, and in the
    /// parameters if they are in the result. rustc: `is_late_bound_map`. `ends`: behind the list, behind the
    /// parameters, and where the `where` or the body begins.
    pub fn late_lifetimes(tape: &Tape, list: usize, ends: [usize; 3]) -> Vec<Symbol> {
        let [list_end, params_end, result_end] = ends;
        let names_it = |from: usize, to: usize, name: Symbol| {
            tape.toks
                .range(from..to)
                .any(|tok| tok.kind == Kind::Lifetime && tok.sym == name)
        };
        // Of `impl A<'a> + 'b` in the parameters, which is a bound.
        let is_impl = |at: &usize| tape.toks.kind(*at) == Kind::Impl;
        let ends_impl = |at: usize| {
            let (mut at, mut depth) = (at, 0);
            while at < params_end {
                match tape.toks.kind(at) {
                    Kind::Lt => depth += 1,
                    Kind::Shl => depth += 2,
                    Kind::Gt => depth -= 1,
                    Kind::Shr => depth -= 2,
                    Kind::Comma if depth <= 0 => return at,
                    kind if kind.is_open() => at = tape.close(at as u32) as usize,
                    _ => {}
                }
                at += 1
            }
            params_end
        };
        let impls: Vec<(usize, usize)> = (list_end..params_end).filter(is_impl).map(|at| (at, ends_impl(at))).collect();
        let in_impl = |name: Symbol| impls.iter().any(|(from, to)| names_it(*from, *to, name));
        let mut late = Vec::new();
        let mut at = list + 1;
        while at < list_end {
            if tape.toks.kind(at) == Kind::Pound {
                at = tape.close(at as u32 + 1) as usize + 1;
                continue;
            }
            if tape.toks.kind(at) != Kind::Lifetime {
                break;
            }
            let name = tape.toks.sym(at);
            let in_bound = tape.toks.kind(at + 1) == Kind::Colon && tape.toks.kind(at + 2) == Kind::Lifetime
                || names_it(list, at, name)
                || names_it(at + 1, list_end, name)
                || names_it(result_end, tape.toks.len(), name)
                || in_impl(name);
            let only_in_result = names_it(params_end, result_end, name) && !names_it(list_end, params_end, name);
            if !in_bound && !only_in_result {
                late.push(name)
            }
            while at < list_end && tape.toks.kind(at) != Kind::Comma {
                at += 1
            }
            at += 1
        }
        late
    }
}
