//! What is said of values that an operator, an index or a call cannot take.
use super::*;
use crate::fail::{unless_wrong, Applicability, Edit, Remark};
use crate::marks::Extent;

/// The traits of the operators from `*` on, and of `*=` and those behind it.
pub(super) const SIGNS: [La; 10] =
    [La::MUL, La::DIV, La::REM, La::ADD, La::SUB, La::SHL, La::SHR, La::BITAND, La::BITXOR, La::BITOR];
pub(super) const ASSIGNS: [La; 10] = [
    La::MUL_A,
    La::DIV_A,
    La::REM_A,
    La::ADD_A,
    La::SUB_A,
    La::SHL_A,
    La::SHR_A,
    La::BITAND_A,
    La::BITXOR_A,
    La::BITOR_A,
];

/// What a value of a builtin type is, as an operand.
#[derive(Clone, Copy, PartialEq)]
enum Operand {
    Number,
    /// A literal whose type is still open.
    Literal,
    /// `char`, `bool` or a raw pointer.
    Other,
}

/// A type with this many references around it.
struct Lent {
    times: usize,
    inner: Ty,
}

/// The right operand of an operator that is of another type than the left one: where it begins, and the type that it
/// should have.
#[derive(Clone, Copy)]
pub struct Misfit {
    pub at: u32,
    pub wanted: Ty,
}

#[derive(PartialEq)]
enum Operator {
    OfIntegers,
    OfFloats,
}

impl Fx<'_> {
    /// The trait of the operator `sign`.
    fn trait_of_sign(&self, sign: u32) -> Option<TraitId> {
        let at = |from: u32, list: &[La]| list.get(sign.checked_sub(from)? as usize).map(|la| self.lang_tr(*la));
        match sign {
            k::EQEQ | k::NE => Some(self.lang_tr(La::EQ)),
            k::LT | k::GT | k::LE | k::GE => Some(self.lang_tr(La::PARTIAL_ORD)),
            _ if (k::MULEQ..=k::OREQ).contains(&sign) => at(k::MULEQ, &ASSIGNS),
            _ => at(k::STAR, &SIGNS),
        }
    }
    fn operand_of(&self, ty: Ty) -> Option<Operand> {
        let ty = self.sh(ty);
        if self.der(ty).0 > MUTREF {
            return Some(Operand::Other);
        }
        if ty.is_local() {
            let is_literal = mods(ty) == 0 && matches!(self.lk(ty), Lt::IntVar | Lt::FloatVar);
            return is_literal.then_some(Operand::Literal);
        }
        if is_int(ty) || is_float(ty) {
            Some(Operand::Number)
        } else {
            (ty == t::CHAR || ty == t::BOOL).then_some(Operand::Other)
        }
    }
    /// An operator of the language takes two numbers of one kind.
    fn kind_of_number(&self, ty: Ty) -> Option<Operator> {
        let ty = self.sh(ty);
        let is_open = |kind: Lt| ty.is_local() && mods(ty) == 0 && self.lk(ty) == kind;
        if is_int(ty) || is_open(Lt::IntVar) {
            Some(Operator::OfIntegers)
        } else {
            (is_float(ty) || is_open(Lt::FloatVar)).then_some(Operator::OfFloats)
        }
    }
    /// `left` and `right` are the operands of the operator at `sign`, whose right side ends at the cursor, but are not
    /// of one type.
    #[cold]
    #[inline(never)]
    pub(super) fn unlike_left(&mut self, left: Ty, right: Ty, sign: u32) {
        let g = self.g;
        let place = crate::spans::right_operand(g, self.p, sign);
        let Err(mut e) = guard(|| self.must(left, right)) else {
            return;
        };
        if e.msg != "mismatched types" {
            e.raise();
        }
        e.tok = place;
        e = e.marking(Extent::UpTo(self.p.max(place + 1)));
        let at = place - 1;
        let sign = g.tok(at);
        let is_comparison = matches!(sign, k::EQEQ | k::NE | k::LT | k::GT | k::LE | k::GE);
        let kinds = (self.operand_of(left), self.operand_of(right));
        let (Some(of_left), Some(of_right), Some(tr)) = (kinds.0, kinds.1, self.trait_of_sign(sign)) else {
            e.raise()
        };
        if is_comparison && of_left != Operand::Literal {
            match Asserted::at(g, place) {
                Some(Asserted::Argument(tok)) => CompileError { tok, ..e }.marking(Extent::Expr).raise(),
                Some(Asserted::Call(call)) => {
                    let label = format!("expected because this is `{}`", self.tn(left));
                    e.beside(call, Extent::Expr, label).raise()
                }
                None => e.raise(),
            }
        }
        let (me, other) = (self.tn(left), self.tn(right));
        if of_left == Operand::Other && !is_comparison {
            let sign = g.tok_text(sign);
            crate::wording::no_operator(g, at, tr, &sign, &me, &[other]).raise();
        }
        let mut no_impl = g.unmet_error(Written::at(at), tr, &me, &[other.clone()]);
        let known = self.norm(left, false);
        if !known.is_local() {
            no_impl = no_impl.about(known);
        }
        if is_float(self.sh(left)) && of_right == Operand::Literal && g.tok(place).kind() == k::INT {
            no_impl = no_impl.remark(Remark {
                level: "help",
                text: "consider using a floating-point literal by writing it with `.0`".into(),
                ways: vec![vec![Edit::behind(place, ".0")]],
                applicability: Applicability::MaybeIncorrect,
                ..Remark::default()
            });
        }
        if sign == k::PLUS {
            match (&me[..], &other[..]) {
                ("{integer}", "{float}") => no_impl.msg = "cannot add a float to an integer".into(),
                ("{float}", "{integer}") => no_impl.msg = "cannot add an integer to a float".into(),
                _ => {}
            }
        }
        // rustc takes such an operator for that of the language, and only then looks for an impl.
        let mut plain = e.clone();
        if let Some(more) = &mut plain.more {
            more.wanted = None;
        }
        if is_comparison {
            self.others.push(plain);
        } else if self.kind_of_number(left) == self.kind_of_number(right) {
            // A literal has its type only from what is wanted here.
            let start = crate::spans::left_operand(g, at);
            if start + 1 == at && g.tok(start).kind() == k::INT && self.has_no_suffix(start) {
                e.tok = start;
                e.raise();
            }
            self.others.push(no_impl);
            self.right_operand = Some(Misfit { at: place, wanted: left });
            plain.raise();
        }
        no_impl.raise()
    }
    /// The operator before the right side that ends at the cursor has two operands of type `ty`, which it does not
    /// take.
    #[cold]
    pub(super) fn no_operator_for(&mut self, ty: Ty, sign: u32) -> ! {
        let g = self.g;
        let at = crate::spans::right_operand(g, self.p, sign) - 1;
        let me = self.tn(ty);
        match self.trait_of_sign(g.tok(at)) {
            Some(tr) => crate::wording::no_operator(g, at, tr, &g.tok_text(g.tok(at)), &me, &[me.clone()]).raise(),
            None => self.err(format!("this operator takes numbers, and has no implementation for `{me}`")),
        }
    }
    /// `e`, about a bound of the impls that were looked at, with what these impls are needed for.
    #[cold]
    pub(super) fn with_impls(&self, e: CompileError) -> CompileError {
        let g = self.g;
        let name = |tr: Asks, args: Ty| {
            let tr = tr.as_trait()?;
            let me = self.trself(tr, args);
            let of = &g.traits[tr];
            // Where an impl of this program is rustc shows that, too.
            if g.own(of.tok) || self.adt_of(self.sh(me)).is_some_and(|a| g.own(g.adts[a].tok)) {
                return None;
            }
            let given = match self.lk_any(self.sh(args)) {
                Lt::Tuple(from) if of.np > 1 => (1..from.len()).map(|i| self.telem(from, i)).collect(),
                _ => vec![],
            };
            let me = self.tn(me);
            let given: Vec<String> = given.into_iter().map(|ty| self.tn(ty)).filter(|name| *name != me).collect();
            Some(format!("required for `{me}` to implement `{}{}`", g.name(of.name), crate::wording::listed(&given)))
        };
        let Some(notes) = self
            .proofs
            .iter()
            .rev()
            .map(|x| name(x.0, x.1))
            .collect::<Option<Vec<String>>>()
        else {
            return e;
        };
        let traits: Vec<Option<TraitId>> = self.proofs.iter().rev().map(|x| x.0.as_trait()).collect();
        let tell = |i: usize| Remark { level: "note", text: notes[i].clone(), ..Remark::default() };
        let notes = crate::unmet::notes_of(&traits, |tr| *tr, tell);
        notes.into_iter().fold(e, CompileError::remark)
    }
    /// The impls that ask for what is looked at now, the last one first, as far as their types are known.
    #[cold]
    pub(super) fn steps_of_proofs(&self) -> Vec<crate::unmet::Step> {
        let known = |x: &(Asks, Ty)| {
            let args = self.norm(x.1, false);
            let goal = crate::unmet::Goal { tr: x.0.as_trait()?, args };
            (!args.is_local()).then_some(crate::unmet::Step::Impl(goal))
        };
        self.proofs.iter().rev().map_while(known).collect()
    }
    /// `ty` without the references around it.
    fn behind_references(&self, ty: Ty) -> Lent {
        let mut lent = Lent { times: 0, inner: self.sh(ty) };
        while mods(lent.inner) != 0 && self.der(lent.inner).0 <= MUTREF {
            lent = Lent { times: lent.times + 1, inner: self.sh(self.der(lent.inner).1) };
        }
        lent
    }
    /// The comparison at `at` of `left`, a reference, with `right`, which has fewer of them: what rustc says of it.
    /// None if what is behind them is not alike.
    #[cold]
    pub(super) fn compares_reference(&self, at: u32, tr: TraitId, left: Ty, right: Ty) -> Option<CompileError> {
        let g = self.g;
        let Lent { times: of_left, inner: me } = self.behind_references(left);
        let Lent { times: of_right, inner: other } = self.behind_references(right);
        let is_number = |ty: Ty| self.kind_of_number(ty).is_some();
        let are_alike = self.same(me, other) != Answer::No
            || is_number(me) && self.kind_of_number(me) == self.kind_of_number(other);
        if of_left <= of_right || !are_alike {
            return None;
        }
        let start = crate::spans::operand_start(g, at);
        let steps = of_left - of_right;
        let lent = (start..at).take_while(|q| g.tok(*q) == k::AND).count();
        let help = |text: &str, way: Edit| Remark {
            level: "help",
            text: text.into(),
            ways: vec![vec![way]],
            applicability: Applicability::MachineApplicable,
            ..Remark::default()
        };
        let stars = |text: &str| help(text, Edit::before(start, "*".repeat(steps)));
        if tr == self.lang_tr(La::PARTIAL_ORD) && of_right == 0 {
            // There only a reference can stand beside a reference.
            let expected = if of_left == 1 { self.tn(left) } else { "&_".into() };
            let label = format!("expected `{expected}`, found {}", self.found(right));
            let e = CompileError::new(at + 1, "mismatched types").with_code(308).label(label);
            return Some(if lent == 0 {
                e.remark(stars("consider dereferencing the borrow"))
            } else {
                e
            });
        }
        // `&&A == &B` asks for `&A == B`.
        let without = |ty: Ty| (0..of_right).fold(self.sh(ty), |ty, _| self.sh(self.der(ty).1));
        let (inner_left, inner_right) = (self.tn(without(left)), self.tn(without(right)));
        let mut e = g.unmet_error(Written::at(at), tr, &inner_left, &[inner_right]);
        if of_right != 0 {
            let of = g.name(g.traits[tr].name);
            let (left, right) = (self.tn(left), self.tn(right));
            e = e.note(format!("required for `{left}` to implement `{of}<{right}>`"));
        }
        Some(match lent {
            0 => e.remark(stars("consider dereferencing here")),
            _ if lent == 1 && steps == 1 => {
                let way = Edit { from: start, to: start + 1, is_behind: false, with: String::new() };
                e.remark(help("consider removing the borrow", way))
            }
            _ => e,
        })
    }
    /// The type of a value in a label: "`u8`", "integer".
    fn found(&self, ty: Ty) -> String {
        match &self.tn(ty)[..] {
            "{integer}" => "integer".into(),
            "{float}" => "floating-point number".into(),
            name => format!("`{name}`"),
        }
    }
    /// `-(60) as u8`: as in rustc a literal is of the type `to` of the cast, through brackets and signs, and that has
    /// no `-`. In `-(60 + 1)` it is not. `from`: what the operand is so far; `at`: the `as`.
    #[cold]
    #[inline(never)]
    pub(super) fn negates_literal(&self, at: u32, from: Ty, to: Ty) {
        if !matches!(self.lk_any(from), Lt::IntVar) {
            return;
        }
        let g = self.g;
        let (mut q, mut end, mut sign) = (crate::spans::operand_start(g, at - 1), at, None);
        loop {
            let t = g.tok(q);
            match t.kind() {
                k::MINUS => sign = Some(q),
                k::BANG => {}
                k::LP | k::LC | k::NTO if q + t.payload() + 1 == end => end -= 1,
                k::INT | k::INTBIG if q + 1 == end => break,
                _ => return,
            }
            q += 1;
        }
        if let Some(sign) = sign {
            self.no_unary(to, sign + 1);
        }
    }
    /// The operator `-` or `!` before the operand at `operand` does not take type `ty`.
    #[cold]
    pub(super) fn no_unary(&self, ty: Ty, operand: u32) -> ! {
        let sign = self.g.tok_text(self.g.tok(operand - 1));
        let name = self.name_with_static(ty, operand);
        let mut e = CompileError::new(operand - 1, format!("cannot apply unary operator `{sign}` to type `{name}`"))
            .with_code(600);
        let of_sign = if sign == "-" { La::NEG } else { La::NOT };
        let own = self.adt_of(ty).map(|a| &self.g.adts[a]).filter(|a| self.g.own(a.tok));
        if let Some(own) = own {
            let tr = self.g.lang_tr(of_sign);
            let of = self.g.name(self.g.traits[tr].name);
            e = e
                .remark(might_be_missing(own, self.g, of, &name))
                .remark(must_be_implemented(self.g, tr));
        }
        if sign == "-" && is_int(self.sh(ty)) {
            e = e.note("unsigned values cannot be negated");
            // `1`, `1u8`
            let text = &self.g.src[self.g.offset(self.g.srcpos(operand))..];
            if text[0] == b'1' && !text[1].is_ascii_digit() {
                let way = Edit {
                    from: operand - 1,
                    to: operand + 1,
                    is_behind: false,
                    with: format!("{name}::MAX"),
                };
                e = e.remark(Remark {
                    level: "help",
                    text: format!("you may have meant the maximum value of `{name}`"),
                    ways: vec![vec![way]],
                    applicability: Applicability::MaybeIncorrect,
                    ..Remark::default()
                });
            }
        }
        e.raise()
    }
    /// Is the number at `at` written without its type?
    fn has_no_suffix(&self, at: u32) -> bool {
        let g = self.g;
        let start = g.offset(g.srcpos(at));
        let text = &g.src[start..start + g.text_len(at)];
        text.iter().all(|c| c.is_ascii_digit() || *c == b'_')
    }
    /// A string that is written there lives as long as the program, and rustc says so.
    pub(super) fn name_with_static(&self, ty: Ty, at: u32) -> String {
        let name = self.tn(ty);
        let is_literal = matches!(self.g.tok(at).kind(), k::STR | k::BSTR);
        match name.strip_prefix('&') {
            Some(rest) if is_literal && !rest.starts_with('\'') => format!("&'static {rest}"),
            None if is_literal && name == "str" => "&'static str".into(),
            _ => name,
        }
    }
    /// `String + right`, where only a `&str` can be added: the error at that. The operator is at `at`.
    #[cold]
    pub(super) fn not_added(&self, right: Ty, at: u32) -> ! {
        let found = match &self.tn(right)[..] {
            "{integer}" => "integer".to_string(),
            "{float}" => "floating-point number".into(),
            name => format!("`{name}`"),
        };
        let e = CompileError::new(at + 1, "mismatched types").label(format!("expected `&str`, found {found}"));
        let g = self.g;
        let (text, with, to) = if found == "`String`" {
            ("consider borrowing here", "&".to_string(), at + 1)
        } else if found == "`char`" && g.tok(at + 1).kind() == k::CHAR {
            let start = g.offset(g.srcpos(at + 1));
            let source = String::from_utf8_lossy(&g.src[start..start + g.text_len(at + 1)]).to_string();
            let inner = source.trim_matches('\'').to_string();
            ("if you meant to write a string literal, use double quotes", format!("\"{inner}\""), at + 2)
        } else {
            e.raise()
        };
        e.remark(Remark {
            level: "help",
            text: text.into(),
            ways: vec![vec![Edit { from: at + 1, to, is_behind: false, with }]],
            applicability: Applicability::MachineApplicable,
            ..Remark::default()
        })
        .raise()
    }
    /// Values of type `container` cannot be indexed by the one of type `index`, which is at `at`.
    #[cold]
    pub(super) fn wrong_index(&self, container: Ty, index: Ty, at: u32) -> ! {
        let g = self.g;
        let container = self.sh(container);
        let whole = self.tn(container);
        let adt = self.adt_of(container).map(|a| &g.adts[a]).filter(|a| g.in_lib(a.module));
        let slice = match (adt.map(|a| g.name(a.name)), self.lk_any(container)) {
            (Some("String"), _) => "str".to_string(),
            (Some("Vec"), Lt::App(_, from)) => format!("[{}]", self.tn(self.telem(from, 0))),
            (Some("Vec"), _) => whole.replacen("Vec<", "[", 1).trim_end_matches('>').to_string() + "]",
            (_, Lt::Array(el, _)) => format!("[{}]", self.tn(el)),
            _ => whole.clone(),
        };
        let index = self.norm(index, false);
        let name = self.tn(index);
        let is_text = slice == "str";
        let label = if is_text {
            "string indices are ranges of `usize`"
        } else {
            "slice indices are of type `usize` or ranges of `usize`"
        };
        let mut e = CompileError::new(at, format!("the type `{slice}` cannot be indexed by `{name}`"))
            .with_code(277)
            .marking(Extent::Expr)
            .label(label)
            .help(format!("the trait `SliceIndex<{slice}>` is not implemented for `{name}`"));
        if is_text && name == "{integer}" {
            e = e.note(
                "you can use `.chars().nth()` or `.bytes().nth()`\nfor more information, see chapter 8 in The Book: \
                 <https://doc.rust-lang.org/book/ch08-02-strings.html#indexing-into-strings>",
            );
        }
        let taken = slice.clone();
        // An array is taken as the slice of it.
        let indexed = if matches!(self.lk_any(container), Lt::Array(..)) {
            slice
        } else {
            whole
        };
        let slice_index = g.all(&g.traits).find(|i| g.name(g.traits[*i].name) == "SliceIndex");
        let of_index = |tr: TraitId| crate::fail::Unmet {
            tr,
            of: "SliceIndex".into(),
            me: (!index.is_local()).then_some(index),
            name: name.clone(),
            args: vec![taken.clone()],
            asked: tr,
            is_formatted: false,
            within: None,
            borrowed: None,
            chain: vec![],
            told: None,
            argument: None,
        };
        let implementers = slice_index.and_then(|tr| crate::implementers::remark(g, &of_index(tr)));
        if let Some(implementers) = implementers {
            e = e.remark(implementers);
        }
        e.note(format!("required for `{indexed}` to implement `Index<{name}>`")).raise()
    }
    /// `a[-1]`: the number at `at` is the index of a value of type `container`.
    #[cold]
    pub(super) fn negative_index(&self, container: Ty, at: u32) -> ! {
        let g = self.g;
        let name = match self.lk_any(container) {
            Lt::Array(el, _) => format!("[{}]", self.tn(el)),
            _ => self.tn(container),
        };
        let start = crate::attr::start_of(g, at - 2);
        let value: String = {
            let mut text = String::new();
            g.write_text(start, at - 2, &mut text);
            text
        };
        CompileError::new(at - 1, format!("negative integers cannot be used to index on a `{name}`"))
            .marking(Extent::UpTo(at + 1))
            .label(format!("cannot use a negative integer for indexing on `{name}`"))
            .remark(Remark {
                level: "help",
                text: format!("to access an element starting from the end of the `{name}`, compute the index"),
                ways: vec![vec![Edit { from: at - 1, to: at - 1, is_behind: false, with: format!("{value}.len() ") }]],
                applicability: Applicability::MachineApplicable,
                ..Remark::default()
            })
            .raise()
    }
    /// `msg`: the closure at or around `tk` has `given` parameters where `wanted` are.
    #[cold]
    pub(super) fn wrong_number_of_parameters(&self, tk: u32, wanted: usize, given: usize, msg: String) -> ! {
        let g = self.g;
        let count = |n: usize| format!("{n} argument{}", if n == 1 { "" } else { "s" });
        let is_start = |q: &u32| matches!(g.tok(*q), k::OR | k::OROR);
        let e = CompileError::new(tk, msg);
        let Some(start) = (tk.saturating_sub(64).max(1)..=tk + 1).rev().find(is_start) else {
            e.raise()
        };
        // The first `|` of the two.
        let first = (start.saturating_sub(64).max(1)..start).rev().find(is_start);
        let start = match first {
            Some(first) if g.tok(start) == k::OR && matches!(g.tok(first - 1), k::LP | k::COMMA | k::EQ) => first,
            _ => start,
        };
        if start >= crate::X0 {
            e.raise();
        }
        let behind = if g.tok(start) == k::OROR {
            start + 1
        } else {
            (start + 1..).find(|q| g.tok(*q) == k::OR).unwrap() + 1
        };
        let takes = format!("takes {}", count(given));
        // rustc marks the call of a method, but the closure that is given to a fn.
        let open = g.tok(start - 1).kind() == k::LP && g.tok(start - 2).kind() == k::IDENT;
        let is_method = open && g.tok(start - 3) == k::DOT;
        let label = format!("expected closure that takes {}", count(wanted));
        let at = match (is_method, open) {
            (true, _) => start - 2,
            (_, true) => crate::spans::path_start(g, start - 2),
            _ => start,
        };
        let mut e = CompileError { tok: at, ..e }
            .label(label)
            .beside(start, Extent::UpTo(behind), takes);
        e = e.marking(match (is_method, open) {
            (true, _) => Extent::Token,
            (_, true) => Extent::UpTo(g.behind_tree(start - 1)),
            _ => Extent::Expr,
        });
        if given == 0 && wanted != 0 {
            let names = vec!["_"; wanted].join(", ");
            let plural = if wanted == 1 { "" } else { "s" };
            e = e.remark(Remark {
                level: "help",
                text: format!("consider changing the closure to take and ignore the expected argument{plural}"),
                ways: vec![vec![Edit { from: start, to: start + 1, is_behind: false, with: format!("|{names}|") }]],
                applicability: Applicability::MachineApplicable,
                ..Remark::default()
            });
        }
        e.raise()
    }
    /// The value of type `ty`, whose expression begins at `start`, is called at `tk`, but is no fn.
    #[cold]
    pub(super) fn not_callable(&self, ty: Ty, start: u32, tk: u32) -> ! {
        let g = self.g;
        let name = self.name_with_static(ty, start);
        let close = tk + g.tok(tk).payload();
        self.unit_called(ty, start, tk);
        let mut e = CompileError::new(start, format!("expected function, found `{name}`"));
        if start + 1 == tk && g.tok(start).kind() == k::IDENT && start < crate::X0 {
            let variable = g.name(g.tok(start).payload());
            if let Some(at) = unless_wrong(|| crate::helps::variable(g, start, variable)).flatten() {
                e = e.beside(at, Extent::Token, format!("`{variable}` has type `{name}`"));
            }
        }
        e.beside(start, Extent::UpTo(close + 1), "").raise()
    }
}

/// `e`, which says that the operator at `sign` does not take values of the types `left` and `right`: with those
/// beside them, and what could be done.
#[cold]
pub fn beside_operator(g: &G, e: CompileError, sign: u32, tr: TraitId, left: &str, right: &str) -> CompileError {
    unless_wrong(|| with_operands(g, e.clone(), sign, tr, left, right)).unwrap_or(e)
}

fn with_operands(g: &G, mut e: CompileError, sign: u32, tr: TraitId, left: &str, right: &str) -> CompileError {
    if sign >= crate::X0 || !crate::spans::ends_operand(g.tok(sign - 1)) {
        return e;
    }
    let start = crate::spans::left_operand(g, sign);
    let level = prec(g.tok(sign).kind());
    let mut end = g.skip_operand(sign + 1);
    while prec(g.tok(end).kind()) > level && g.tok(end).kind() == g.tok(end) {
        end = g.skip_operand(end + 1);
    }
    e = e
        .beside(start, Extent::UpTo(sign), left)
        .beside(sign + 1, Extent::UpTo(end), right);
    let help = |text: &str, way: Vec<Edit>| Remark {
        level: "help",
        text: text.into(),
        ways: vec![way],
        applicability: Applicability::MachineApplicable,
        ..Remark::default()
    };
    let owned = Edit::behind(sign - 1, ".to_owned()");
    if g.tok(sign) == k::PLUS && left == "&str" && right == "&str" {
        return e
            .label("`+` cannot be used to concatenate two `&str` strings")
            .note("string concatenation requires an owned `String` on the left")
            .remark(help("create an owned `String` from a string reference", vec![owned]));
    }
    if g.tok(sign) == k::PLUS && left == "&str" && right == "String" {
        let lent = Edit { from: sign + 1, to: sign + 1, is_behind: false, with: "&".into() };
        return e
            .label("`+` cannot be used to concatenate a `&str` with a `String`")
            .remark(help("create an owned `String` on the left and add a borrow on the right", vec![owned, lent]));
    }
    if let Some(e) = without_reference(g, &e, sign, left, start) {
        return e;
    }
    if left == right {
        if let Some(bound) = crate::helps::restricted_operand(g, sign, tr, left) {
            return e.remark(bound);
        }
    }
    // A type of this program could have the trait.
    let is_own = |a: &&Adt| g.name(a.name) == left && g.mine(a.tok);
    let Some(a) = g.own_adts().map(|i| &g.adts[i]).find(is_own) else {
        return e;
    };
    let name = g.name(g.traits[tr].name);
    let of_other = if left == right {
        String::new()
    } else {
        format!("<{right}>")
    };
    let derived = match name {
        "PartialEq" => Some("PartialEq"),
        "PartialOrd" => Some("PartialEq, PartialOrd"),
        _ => None,
    };
    let head = crate::attr::head_of(g, a.tok - 1);
    e = e.remark(might_be_missing(a, g, &format!("{name}{of_other}"), left));
    if derived.is_none() {
        e = e.remark(must_be_implemented(g, tr));
    }
    if let Some(derived) = derived {
        let attribute = Edit { from: head, to: head, is_behind: false, with: format!("#[derive({derived})]\n") };
        let text = format!("consider annotating `{left}` with `#[derive({derived})]`");
        e = e.remark(Remark { applicability: Applicability::MaybeIncorrect, ..help(&text, vec![attribute]) });
    }
    e
}

/// `e` with the proposal to go through the reference that `left` is, if a number is behind it.
fn without_reference(g: &G, e: &CompileError, sign: u32, left: &str, start: u32) -> Option<CompileError> {
    let behind = |name: &str| name.strip_prefix("&mut ").or(name.strip_prefix('&')).map(String::from);
    let inner = behind(left)?;
    let number = behind(&inner).unwrap_or_else(|| inner.clone());
    let numbers = [
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f16", "f32", "f64",
        "f128",
    ];
    if !numbers.contains(&&number[..]) {
        return None;
    }
    let sign = g.tok_text(g.tok(sign));
    let text = format!("`{sign}` can be used on `{inner}` if you dereference the left-hand side");
    let ways = vec![vec![Edit::before(start, "*")]];
    let applicability = Applicability::MachineApplicable;
    Some(
        e.clone()
            .remark(Remark { level: "help", text, ways, applicability, ..Remark::default() }),
    )
}

/// `e` says that `a += b` at its token is not possible for a value of the type called `left`.
#[cold]
pub fn beside_assignment(g: &G, e: CompileError, tr: TraitId, left: &str) -> CompileError {
    let with_places = || {
        let start = e.tok;
        let sign = (start..).find(|q| (k::MULEQ..=k::OREQ).contains(&g.tok(*q)))?;
        let text = g.tok_text(g.tok(sign));
        let end = crate::marks::behind(g, sign + 1, Extent::Expr, "");
        let whole = e.clone().unlabelled().marking(Extent::UpTo(end));
        let label = format!("cannot use `{text}` on type `{left}`");
        let marked = whole.beside(start, Extent::UpTo(sign), label);
        if let Some(e) = without_reference(g, &marked, sign, left, start) {
            return Some(e);
        }
        let is_own = |a: &&Adt| g.name(a.name) == left && g.mine(a.tok);
        let own = crate::around::own_adts(g).find(is_own);
        Some(match own {
            Some(own) => {
                let name = g.name(g.traits[tr].name);
                marked
                    .remark(might_be_missing(own, g, name, left))
                    .remark(must_be_implemented(g, tr))
            }
            None => marked,
        })
    };
    let known = (e.tok < crate::X0).then(|| unless_wrong(with_places).flatten()).flatten();
    known.unwrap_or(e)
}

/// The type `a` of this program, called `name`, could have the trait `of`.
fn might_be_missing(a: &Adt, g: &G, of: &str, name: &str) -> Remark {
    let place = crate::fail::Labelled {
        tok: crate::attr::head_of(g, a.tok - 1),
        extent: Extent::NameOfItem,
        label: format!("must implement `{of}`"),
    };
    let text = format!("an implementation of `{of}` might be missing for `{name}`");
    Remark { level: "note", text, places: vec![place], ..Remark::default() }
}

/// Where the trait `tr` is, which the type at hand has not.
fn must_be_implemented(g: &G, tr: TraitId) -> Remark {
    let of = &g.traits[tr];
    let word = (1..of.tok).rev().find(|q| g.tok(*q) == kw(s::TRAIT));
    let place = word.map(|word| crate::fail::Labelled {
        tok: crate::attr::head_of(g, word),
        extent: Extent::Definition,
        label: String::new(),
    });
    let text = format!("the trait `{}` must be implemented", g.name(of.name));
    Remark { level: "note", text, places: place.into_iter().collect(), ..Remark::default() }
}

/// The operators with two operands between these tokens that are in no bracket.
fn signs(g: &G, from: u32, to: u32) -> Vec<u32> {
    let mut found = vec![];
    let mut q = from;
    while q < to {
        // The `<` of a type is none.
        if g.tok(q) == kw(s::AS) {
            q = g.skip_ty(q + 1);
        } else if g.tok(q) == k::PATH && g.tok(q + 1) == k::LT {
            q = g.skip_angles(q + 1);
        }
        let is_sign = crate::wording::operator(g, g.tok(q)).is_some() || matches!(g.tok(q), k::ANDAND | k::OROR);
        if q > from && q < to && is_sign && crate::spans::ends_operand(g.tok(q - 1)) {
            found.push(q);
        }
        q = g.behind_tree(q);
    }
    found
}

/// `e` says that an operand of `a == b` or `a && b` is of a wrong type, and is at the first token of the whole: puts it
/// at that operand. The body was read up to `cursor`.
#[cold]
pub fn at_operand(g: &G, e: CompileError, cursor: u32) -> CompileError {
    let of_whole = |more: &crate::fail::More| more.wanted.is_none() || more.label.ends_with("found `bool`");
    // In what a macro has made the cursor says nothing of the text.
    let is_text = (e.tok + 1..crate::X0).contains(&cursor);
    if !e.has_code("E0308") || e.at.is_some() || !is_text || e.more.as_deref().is_none_or(of_whole) {
        return e;
    }
    let is_logic = |q: u32| matches!(g.tok(q), k::ANDAND | k::OROR);
    if is_logic(cursor - 1) && crate::spans::ends_operand(g.tok(cursor - 2)) {
        return e.marking(Extent::UpTo(cursor - 1));
    }
    let is_sign = |q: &u32| matches!(g.tok(*q), k::EQEQ..=k::GE) || is_logic(*q);
    let sign = signs(g, e.tok, cursor).into_iter().rfind(is_sign);
    match sign {
        Some(sign) => CompileError { tok: sign + 1, spot: sign + 1, ..e }.marking(Extent::UpTo(cursor)),
        None => e,
    }
}

/// Where rustc tells that the two values are unlike that `assert_eq!` or a macro like it compares.
enum Asserted {
    /// At the second one.
    Argument(u32),
    /// At the call of the macro.
    Call(u32),
}

impl Asserted {
    /// If `place` is the second value in what such a macro has made.
    fn at(g: &G, place: u32) -> Option<Asserted> {
        let is_right = place >= crate::X0
            && g.tok(place) == k::STAR
            && g.tok(place + 1).kind() == k::IDENT
            && g.name(g.tok(place + 1).payload()) == "right_val";
        let call = Some(g.srcpos(place)).filter(|call| is_right && *call < crate::X0)?;
        let name = crate::invocation::name_of_call(g, call)?;
        if !matches!(&name[..], "assert_eq" | "debug_assert_eq") {
            return Some(Asserted::Call(call));
        }
        let open = (call..).find(|q| g.tok(*q) == k::BANG)? + 1;
        let arguments = crate::spans::list(g, open + 1, open + g.tok(open).payload());
        arguments.get(1).copied().map(Asserted::Argument)
    }
}

/// When something is told of an operation, among what is told of its operands.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Turn {
    /// It is about nothing else than the place where it is.
    Here,
    /// The whole is of another type than wanted.
    Whole,
    /// No impl takes these operands. rustc looks for one only behind what is wrong with the types.
    NoImpl,
}

/// The last operand of the operation that `e` is about, and whether it is told before or behind what is told of that.
#[cold]
pub fn turn(g: &G, e: &CompileError) -> Option<(u32, Turn)> {
    let at = Written::at(e.tok).token()?;
    let is_sign = |q: u32| crate::wording::operator(g, g.tok(q)).is_some() && crate::spans::ends_operand(g.tok(q - 1));
    let more = e.more.as_ref()?;
    // What `assert_eq!` compares is told at its call.
    let is_asserted = || crate::invocation::name_of_call(g, at).is_some_and(|name| name.contains("assert_"));
    if more.unmet.is_some() && at < crate::X0 && is_asserted() {
        return Some((at, Turn::NoImpl));
    }
    if more.unmet.is_some() && is_sign(at) {
        let is_comparison = matches!(g.tok(at), k::EQEQ | k::NE | k::LT | k::GT | k::LE | k::GE);
        let is_literal = matches!(g.tok(at + 1).kind(), k::INT..=k::BSTR);
        return (!(is_comparison && is_literal)).then_some((at + 1, Turn::NoImpl));
    }
    if more.wanted.is_none() {
        return None;
    }
    let end = crate::marks::behind(g, at, Extent::Expr, "");
    let sign = signs(g, at, end).last().copied();
    Some((sign? + 1, Turn::Whole))
}
