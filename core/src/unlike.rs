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
    /// The type of fn `f` with the arguments that have these names: `fn(u8) -> T {path::<T>}`.
    #[cold]
    pub fn name_of_fn(&self, f: FnId, args: &[String]) -> String {
        let f = &self.fns[f];
        let named = |ty: Ty| {
            let given = |i: usize| args.get(i).cloned().unwrap_or("_".into());
            crate::wording::replace_params(&self.tyname(ty), given)
        };
        let params = self.list(f.params);
        let params: Vec<String> = params.iter().map(|ty| named(*ty)).collect();
        let unsafety = if f.unsaf { "unsafe " } else { "" };
        let abi = if f.cabi {
            format!("extern \"{}\" ", crate::calls::ABIS[f.abi as usize])
        } else {
            String::new()
        };
        let result = (f.ret != t::UNIT).then(|| named(f.ret));
        let path = self.path_of_fn(f, args, &named);
        let (lifetimes, signature) = self.signature(params, "", result, f.has_self);
        format!("{lifetimes}{unsafety}{abi}{signature} {{{path}}}")
    }
    /// What the type of the fn `f` itself is.
    fn kind_of_item(&self, f: FnId) -> &'static str {
        let f = &self.fns[f];
        match f.constructs().map(dk) {
            None => "fn item",
            Some(d::VARIANT) => "enum constructor",
            _ => "struct constructor",
        }
    }
    /// How rustc calls a type where it says what kind of type it is, and not each detail.
    #[cold]
    pub fn kind_of_type(&self, ty: Ty) -> String {
        let quoted = || format!("`{}`", self.tyname(ty));
        if is_ptr(ty) || ty.is_local() {
            return quoted();
        }
        match self.look(ty) {
            Tk::FnDef(f, _) => self.kind_of_item(f).into(),
            Tk::FnPtr(..) => "fn pointer".into(),
            Tk::Closure(c, _) => match self.clos[c].kind.peek() {
                CloKind::Async => "`async` block",
                CloKind::Gen => "`gen` block",
                CloKind::AsyncGen => "`async gen` block",
                CloKind::Coroutine | CloKind::StaticCoroutine => "coroutine",
                _ => "closure",
            }
            .into(),
            Tk::Param(_) => format!("type parameter {}", quoted()),
            Tk::Proj(item, _) if !self.opaque(item) => "associated type".into(),
            Tk::Proj(item, _) => {
                let item = &self.atys[item];
                let bounds = self.bounds.slice(item.b0, item.nb as usize);
                let is_future = bounds.iter().any(|b| self.trait_of_bound(*b) == self.lang_trait(La::FUTURE));
                if is_future { "future" } else { "opaque type" }.into()
            }
            Tk::Dyn(..) => {
                let name = self.dyn_name(ty);
                let end = name.find(['<', '+']).unwrap_or(name.len());
                format!("`{}`", name[..end].trim_end())
            }
            _ => format!("`{}`", crate::typenames::for_label(self, || self.tyname(ty))),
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
        if want == Ty::NONE || is == Ty::NONE {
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
        if is_ptr(want) || is_ptr(is) || Ty::any_local([want, is]) {
            return None;
        }
        match (self.look(want), self.look(is)) {
            (Tk::Array(a, n), Tk::Array(b, m)) if a == b => {
                let size = |n: Len| n.said(|n| self.tyname(n));
                Some(format!("{ARRAY_SIZES} {}, found one with a size of {}", size(n), size(m)))
            }
            (Tk::Dyn(..), Tk::Dyn(..)) => {
                let name = |ty: Ty| format!("trait `{}`", self.dyn_name(ty).trim_start_matches("dyn "));
                Some(expected_found(&name(want), &name(is)))
            }
            (Tk::FnPtr(a), Tk::FnPtr(b)) => {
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
            (Tk::App(a, args), Tk::App(b, others)) if (a, args.len()) == (b, others.len()) => {
                let args = self.list(args);
                let others = self.list(others);
                let (want, is) = args.iter().zip(others).find(|(a, b)| a != b)?;
                self.unlike_within(*want, *is)
            }
            (Tk::Val(a, ..), Tk::Val(b, ..)) if a == b => {
                Some(format!("expected `{}`, found `{}`", self.tyname(want), self.tyname(is)))
            }
            (Tk::Tuple(a), Tk::Tuple(b)) if a.len() != b.len() => {
                let (n, m) = (a.len(), b.len());
                Some(format!("expected a tuple with {n} element{}, found one with {m} element{}", plural(n), plural(m)))
            }
            _ => None,
        }
    }
}

