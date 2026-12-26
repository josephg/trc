//! Names of types in messages, also of those that are not known whole, and what rustc says beside an error of two types
//! that are not the same. Only for errors.
use super::*;

const ARRAY_SIZES: &str = "expected an array with a size of";

/// "s" if there is not exactly one.
fn plural(n: u32) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

fn expected_found(want: &str, is: &str) -> String {
    let different = if want == is { "a different " } else { "" };
    format!("expected {want}, found {different}{is}")
}

impl G {
    /// How rustc calls a type where it says what kind of type it is, and not each detail.
    #[cold]
    pub fn kind_of_type(&self, ty: Ty) -> String {
        let quoted = || format!("`{}`", self.tyname(ty));
        if is_ptr(ty) || ty & LOCAL != 0 {
            return quoted();
        }
        match self.tys[ty as usize] {
            Tk::FnDef(..) => "fn item".into(),
            Tk::FnPtr(..) => "fn pointer".into(),
            Tk::Closure(c, _) => match self.clos[c as usize].kind {
                CORO => "`async` block",
                GENR => "`gen` block",
                AGEN => "`async gen` block",
                COR | SCOR => "coroutine",
                _ => "closure",
            }
            .into(),
            Tk::Param(_) => format!("type parameter {}", quoted()),
            Tk::Proj(item, _) if !self.opaque(item) => "associated type".into(),
            Tk::Proj(item, _) => {
                let item = &self.atys[item as usize];
                let bounds = self.bounds.slice(item.b0 as usize, item.nb as usize);
                let is_future = bounds.iter().any(|b| b.tr == self.lang[La::FUTURE as usize]);
                if is_future { "future" } else { "opaque type" }.into()
            }
            Tk::Dyn(..) => {
                let name = self.dyn_name(ty);
                let end = name.find(['<', '+']).unwrap_or(name.len());
                format!("`{}`", name[..end].trim_end())
            }
            _ => quoted(),
        }
    }
    /// What is said beside an error of a value that is an `is` and should be a `want`.
    #[cold]
    pub fn mismatch_label(&self, want: Ty, is: Ty) -> String {
        let inner = self.unlike_within(want, is);
        inner.unwrap_or_else(|| expected_found(&self.kind_of_type(want), &self.kind_of_type(is)))
    }
    /// What differs below the same pointers and in the same types, if that has words of its own.
    fn unlike_within(&self, want: Ty, is: Ty) -> Option<String> {
        if want == NONE || is == NONE {
            return None;
        }
        if is_ptr(want) && is_ptr(is) {
            let ((kind, want), (other, is)) = (self.deref(want), self.deref(is));
            let is_ref = |kind: u32| kind <= MUTREF;
            return if kind == other {
                self.unlike_within(want, is)
            } else if is_ref(kind) == is_ref(other) {
                Some("types differ in mutability".into())
            } else {
                None
            };
        }
        if is_ptr(want) || is_ptr(is) || (want | is) & LOCAL != 0 {
            return None;
        }
        match (self.tys[want as usize], self.tys[is as usize]) {
            (Tk::Array(a, n), Tk::Array(b, m)) if a == b => {
                let size = |n: u32| if n < LEN { n.to_string() } else { self.tyname(n & !LEN) };
                Some(format!("{ARRAY_SIZES} {}, found one with a size of {}", size(n), size(m)))
            }
            (Tk::Dyn(..), Tk::Dyn(..)) => {
                let name = |ty: Ty| format!("trait `{}`", self.dyn_name(ty).trim_start_matches("dyn "));
                Some(expected_found(&name(want), &name(is)))
            }
            (Tk::FnPtr(a, _), Tk::FnPtr(b, _)) => {
                let ((params, _, a), (others, _, b)) = (self.ptr_sig(a), self.ptr_sig(b));
                let abi = |marks: u8| match crate::calls::abi_text(marks) {
                    text if text.is_empty() => "\"Rust\"".into(),
                    text => text["extern ".len()..].trim_end().to_string(),
                };
                let safety = |marks: u8| if marks & 2 != 0 { "unsafe" } else { "safe" };
                if (a ^ b) & 2 != 0 {
                    Some(format!("expected {} fn, found {} fn", safety(a), safety(b)))
                } else if abi(a) != abi(b) {
                    Some(format!("expected {} fn, found {} fn", abi(a), abi(b)))
                } else if params.len() != others.len() {
                    Some("incorrect number of function parameters".into())
                } else {
                    None
                }
            }
            (Tk::App(a, args, n), Tk::App(b, others, m)) if (a, n) == (b, m) => {
                let args = self.tylist.slice(args as usize, n as usize);
                let others = self.tylist.slice(others as usize, n as usize);
                let (want, is) = args.iter().zip(others).find(|(a, b)| a != b)?;
                self.unlike_within(*want, *is)
            }
            (Tk::Val(a, ..), Tk::Val(b, ..)) if a == b => {
                Some(format!("expected `{}`, found `{}`", self.tyname(want), self.tyname(is)))
            }
            (Tk::Tuple(_, n), Tk::Tuple(_, m)) if n != m => {
                Some(format!("expected a tuple with {n} element{}, found one with {m} element{}", plural(n), plural(m)))
            }
            _ => None,
        }
    }
}

impl Fx<'_> {
    /// The name of a type. What is not known of it is `_`.
    #[cold]
    pub fn tn(&self, ty: Ty) -> String {
        let ty = self.norm(ty, false);
        if ty & LOCAL == 0 || ty == NONE {
            return self.g.tyname(ty);
        }
        if is_ptr(ty) {
            let (kind, below) = self.der(ty);
            return format!("{}{}", POINTERS[kind as usize], self.tn(below));
        }
        let names = |first: u32, count: u32| {
            let types = (first..first + count).map(|i| self.tn(self.ltl[i as usize]));
            types.collect::<Vec<_>>().join(", ")
        };
        match self.lt[(ty & (LOCAL - 1)) as usize] {
            Lt::IntVar => "{integer}".into(),
            Lt::FloatVar => "{float}".into(),
            Lt::Tuple(first, 1) => format!("({},)", names(first, 1)),
            Lt::Tuple(first, count) => format!("({})", names(first, count)),
            Lt::Array(of, n) => {
                let n = self.ln(n);
                let size = if Self::ln_open(n) || n >= LEN {
                    "_".into()
                } else {
                    n.to_string()
                };
                format!("[{}; {size}]", self.tn(of))
            }
            Lt::Slice(of) => format!("[{}]", self.tn(of)),
            Lt::App(adt, first, count) => {
                let args: Vec<Ty> = (first..first + count).map(|i| self.norm(self.ltl[i as usize], false)).collect();
                let by_default = self.g.by_default(adt, &args) as u32;
                format!("{}<{}>", self.g.name(self.g.adts[adt as usize].name), names(first, count - by_default))
            }
            Lt::FnDef(f, _) => format!("fn item {{{}}}", self.g.name(self.g.fns[f as usize].name)),
            Lt::Opq(..) => "impl Trait".into(),
            _ => "_".into(),
        }
    }
    /// `G::mismatch_label` for types that may not be known whole.
    #[cold]
    pub(super) fn mismatch_label(&self, want: Ty, is: Ty) -> String {
        let (want, is) = (self.norm(want, false), self.norm(is, false));
        let inner = self.g.unlike_within(want, is);
        inner.unwrap_or_else(|| expected_found(&self.kind_of_type(want), &self.kind_of_type(is)))
    }
    fn kind_of_type(&self, ty: Ty) -> String {
        if ty & LOCAL == 0 || ty == NONE {
            return self.g.kind_of_type(ty);
        }
        if !is_ptr(ty) {
            match self.lt[(ty & (LOCAL - 1)) as usize] {
                Lt::IntVar => return "integer".into(),
                Lt::FloatVar => return "floating-point number".into(),
                Lt::FnDef(..) => return "fn item".into(),
                Lt::FnPtr(..) => return "fn pointer".into(),
                Lt::Opq(..) => return "opaque type".into(),
                _ => {}
            }
        }
        format!("`{}`", self.tn(ty))
    }
}
