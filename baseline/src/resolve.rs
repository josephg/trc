//! Item collection and import resolution: AST -> `Program` with complete module tables.
use crate::ast::{self, Item, ItemKind, UseKind, UseTree};
use crate::lexer::sym;
use crate::program::*;
use crate::types::*;
use crate::util::*;
use std::rc::Rc;

struct Import {
    module: u32,
    pos: u32,
    vis: VisScope,
    /// For globs the whole path, otherwise including the imported name.
    path: Vec<Symbol>,
    glob: bool,
    bind_as: Symbol,
    /// `use a::{self}` imports only the type namespace.
    type_only: bool,
    resolved: bool,
}
struct Resolver<'a> {
    p: Program<'a>,
    imports: Vec<Import>,
    impls: Vec<(u32, &'a ast::Type, &'a [Item])>,
}

pub fn resolve<'a>(items: &'a [Item], strs: Vec<Vec<u8>>, mut names: Interner<'a>) -> Res<Program<'a>> {
    let mut builtin_types = FxMap::default();
    for i in INT_TYS {
        builtin_types.insert(names.intern(i.name()), Def::Prim(Ty::int(i)));
    }
    for (n, t) in [("bool", Ty::BOOL), ("char", Ty::CHAR), ("str", Ty::STR)] {
        builtin_types.insert(names.intern(n), Def::Prim(t));
    }
    let [core, mem, size_of, min, max] = ["core", "mem", "size_of", "MIN", "MAX"].map(|s| names.intern(s));
    builtin_types.insert(core, Def::Mod(1));
    let p = Program {
        names, strs, types: Types::new(), modules: Vec::new(), fns: Vec::new(), adts: Vec::new(), consts: Vec::new(),
        statics: Vec::new(), aliases: Vec::new(), variants: FxMap::default(), assoc: FxMap::default(), builtin_types,
        layouts: Vec::new(), min_max: [min, max],
    };
    let mut r = Resolver { p, imports: Vec::new(), impls: Vec::new() };
    // Module 0 is the crate root; 1 and 2 are `core` and `core::mem`.
    r.p.modules.resize_with(3, Module::default);
    r.p.modules[2].parent = Some(1);
    let public = |def| Binding { def, vis: VisScope::Public, origin: Origin::Item, ambiguous: false };
    r.p.modules[1].types.insert(mem, public(Def::Mod(2)));
    r.p.modules[2].values.insert(size_of, public(Def::SizeOf));
    r.collect(items, 0)?;
    r.resolve_imports()?;
    r.collect_impls()?;
    Ok(r.p)
}

impl<'a> Resolver<'a> {
    fn vis(&mut self, vis: &ast::Vis, module: u32) -> Res<VisScope> {
        Ok(match vis {
            ast::Vis::Private => VisScope::Within(module),
            ast::Vis::Public => VisScope::Public,
            ast::Vis::Crate => VisScope::Within(0),
            // Restrictions name ancestor modules, which `self`, `super` and `crate` paths reach before imports exist.
            ast::Vis::In(path) => match self.p.resolve_path(&path.segs, Ns::Type, module, None, path.pos)? {
                Def::Mod(m) => VisScope::Within(m),
                _ => bail!(path.pos, "expected a module"),
            },
        })
    }
    fn define(&mut self, module: u32, ns: Ns, name: Symbol, def: Def, vis: VisScope, pos: u32) -> Res<()> {
        let m = &mut self.p.modules[module as usize];
        let table = if ns == Ns::Type { &mut m.types } else { &mut m.values };
        let b = Binding { def, vis, origin: Origin::Item, ambiguous: false };
        if table.insert(name, b).is_some() {
            bail!(pos, "`{}` is defined twice", self.p.names.name(name));
        }
        Ok(())
    }

    fn collect(&mut self, items: &'a [Item], module: u32) -> Res<()> {
        for item in items {
            let pos = item.pos;
            let vis = self.vis(&item.vis, module)?;
            match &item.kind {
                ItemKind::Mod(name, items) => {
                    let id = self.p.modules.len() as u32;
                    self.p.modules.push(Module { parent: Some(module), ..Module::default() });
                    self.define(module, Ns::Type, *name, Def::Mod(id), vis, pos)?;
                    self.collect(items, id)?;
                }
                ItemKind::Use(tree) => self.collect_use(tree, &[], module, vis)?,
                ItemKind::Fn(f) => {
                    let def = self.add_fn(f, pos, module, None);
                    self.define(module, Ns::Value, f.name, def, vis, pos)?;
                }
                ItemKind::Extern(items) => {
                    for item in items {
                        let ItemKind::Fn(f) = &item.kind else { unreachable!() };
                        let vis = self.vis(&item.vis, module)?;
                        let def = self.add_fn(f, item.pos, module, None);
                        self.define(module, Ns::Value, f.name, def, vis, item.pos)?;
                    }
                }
                ItemKind::Struct(s) => {
                    let id = self.add_adt(s.name, AdtAst::Struct(s), pos, module);
                    self.define(module, Ns::Type, s.name, Def::Adt(id), vis, pos)?;
                    if s.ctor != ast::CtorKind::Named {
                        self.define(module, Ns::Value, s.name, Def::Ctor(id), vis, pos)?;
                    }
                }
                ItemKind::Enum(e) => {
                    let id = self.add_adt(e.name, AdtAst::Enum(e), pos, module);
                    self.define(module, Ns::Type, e.name, Def::Adt(id), vis, pos)?;
                    for (i, v) in e.variants.iter().enumerate() {
                        if self.p.variants.insert((id, v.name), i as u32).is_some() {
                            bail!(v.pos, "variant `{}` is defined twice", self.p.names.name(v.name));
                        }
                    }
                }
                ItemKind::Const(c) => {
                    let def = self.add_const(c, pos, module, None);
                    self.define(module, Ns::Value, c.name, def, vis, pos)?;
                }
                ItemKind::Static(s) => {
                    let id = self.p.statics.len() as u32;
                    self.p.statics.push(ConstDef { ast: s, pos, module, self_ty: None, ty: None, state: State::Todo, value: None });
                    self.define(module, Ns::Value, s.name, Def::Static(id), vis, pos)?;
                }
                ItemKind::Alias(name, ty) => {
                    let id = self.p.aliases.len() as u32;
                    self.p.aliases.push(Alias { ast: ty, module, state: State::Todo, ty: Ty::UNIT });
                    self.define(module, Ns::Type, *name, Def::Alias(id), vis, pos)?;
                }
                ItemKind::Impl(ty, items) => self.impls.push((module, ty, items)),
            }
        }
        Ok(())
    }
    fn add_fn(&mut self, ast: &'a ast::Fn, pos: u32, module: u32, self_ty: Option<Ty>) -> Def {
        self.p.fns.push(FnDef { ast, pos, module, self_ty, params: Rc::new([]), ret: Ty::UNIT });
        Def::Fn(self.p.fns.len() as u32 - 1)
    }
    fn add_const(&mut self, ast: &'a ast::Const, pos: u32, module: u32, self_ty: Option<Ty>) -> Def {
        self.p.consts.push(ConstDef { ast, pos, module, self_ty, ty: None, state: State::Todo, value: None });
        Def::Const(self.p.consts.len() as u32 - 1)
    }
    fn add_adt(&mut self, name: Symbol, ast: AdtAst<'a>, pos: u32, module: u32) -> u32 {
        let (fields_state, layout_state) = (State::Todo, State::Todo);
        self.p.adts.push(Adt { name, pos, module, ast, variants: Vec::new(), fields_state, layout_state });
        self.p.adts.len() as u32 - 1
    }

    /// Flattens a use tree into single and glob imports.
    fn collect_use(&mut self, tree: &UseTree, prefix: &[Symbol], module: u32, vis: VisScope) -> Res<()> {
        let mut path = [prefix, &tree.prefix].concat();
        let (mut glob, mut type_only, mut bind_as) = (false, false, sym::SELF);
        match &tree.kind {
            UseKind::Group(trees) => {
                for t in trees {
                    self.collect_use(t, &path, module, vis)?;
                }
                return Ok(());
            }
            UseKind::Glob => glob = true,
            UseKind::Simple(rename) => {
                if path.len() > 1 && path.last() == Some(&sym::SELF) {
                    path.pop();
                    type_only = true;
                }
                bind_as = rename.unwrap_or(*path.last().unwrap());
                if [sym::SELF, sym::SUPER, sym::CRATE].contains(&bind_as) {
                    bail!(tree.pos, "this import needs a name");
                }
            }
        }
        if path.is_empty() {
            path.push(sym::CRATE);
        }
        self.imports.push(Import { module, pos: tree.pos, vis, path, glob, bind_as, type_only, resolved: false });
        Ok(())
    }

    /// Imports can go through other imports, so iterate until no module table changes.
    fn resolve_imports(&mut self) -> Res<()> {
        let mut rounds = 0;
        loop {
            let mut changed = false;
            for i in 0..self.imports.len() {
                changed |= self.resolve_import(i)?;
            }
            rounds += 1;
            if !changed {
                break;
            }
            if rounds > 10_000 {
                bail!(0, "import resolution does not converge");
            }
        }
        match self.imports.iter().find(|i| !i.resolved) {
            Some(i) => bail!(i.pos, "unresolved import `{}`", self.p.names.name(*i.path.last().unwrap())),
            None => Ok(()),
        }
    }
    /// The binding of the path in one namespace, as far as currently known.
    fn lookup(&self, module: u32, path: &[Symbol], ns: Ns) -> Option<Binding> {
        let of = |def| Binding { def, vis: VisScope::Public, origin: Origin::Item, ambiguous: false };
        let in_module = |m: u32, name: &Symbol, ns| {
            let m = &self.p.modules[m as usize];
            if ns == Ns::Type { m.types.get(name) } else { m.values.get(name) }.copied()
        };
        let mut cur: Option<Def> = None;
        for (i, seg) in path.iter().enumerate() {
            let ns = if i + 1 == path.len() { ns } else { Ns::Type };
            let b = match (*seg, cur) {
                (sym::CRATE, None) => of(Def::Mod(0)),
                (sym::SELF, None) => of(Def::Mod(module)),
                (sym::SUPER, None) => of(Def::Mod(self.p.modules[module as usize].parent?)),
                (sym::SUPER, Some(Def::Mod(m))) => of(Def::Mod(self.p.modules[m as usize].parent?)),
                (_, None) => in_module(module, seg, ns).or_else(|| {
                    self.p.builtin_types.get(seg).filter(|_| ns == Ns::Type).map(|&d| of(d))
                })?,
                (_, Some(Def::Mod(m))) => in_module(m, seg, ns)?,
                (_, Some(Def::Adt(a))) => of(Def::Variant(a, *self.p.variants.get(&(a, *seg))?)),
                _ => return None,
            };
            if i + 1 == path.len() {
                return Some(b);
            }
            cur = Some(b.def);
        }
        None
    }
    /// Returns whether a table changed.
    fn resolve_import(&mut self, i: usize) -> Res<bool> {
        let im = &self.imports[i];
        let (module, vis, name, pos) = (im.module, im.vis, im.bind_as, im.pos);
        let mut changed = false;
        if !im.glob {
            for ns in [Ns::Type, Ns::Value] {
                if ns == Ns::Value && self.imports[i].type_only {
                    continue;
                }
                let Some(b) = self.lookup(module, &self.imports[i].path, ns) else { continue };
                let vis = self.narrower(vis, b.vis);
                self.imports[i].resolved = true;
                changed |= self.bind(module, ns, name, Binding { vis, origin: Origin::Use, ..b }, pos)?;
            }
            return Ok(changed);
        }
        let Some(target) = self.lookup(module, &im.path, Ns::Type) else { return Ok(false) };
        self.imports[i].resolved = true;
        let origin = Origin::Glob(i as u32);
        match target.def {
            Def::Mod(m) if m == module => {}
            Def::Mod(m) => {
                for ns in [Ns::Type, Ns::Value] {
                    let t = &self.p.modules[m as usize];
                    let table = if ns == Ns::Type { &t.types } else { &t.values };
                    let visible: Vec<(Symbol, Binding)> =
                        table.iter().filter(|(_, b)| self.visible(b.vis, module)).map(|(n, b)| (*n, *b)).collect();
                    for (name, b) in visible {
                        let vis = self.narrower(vis, b.vis);
                        changed |= self.bind(module, ns, name, Binding { vis, origin, ..b }, pos)?;
                    }
                }
            }
            Def::Adt(a) if self.p.adts[a as usize].is_enum() => {
                let AdtAst::Enum(e) = self.p.adts[a as usize].ast else { unreachable!() };
                for (v, variant) in e.variants.iter().enumerate() {
                    let b = Binding { def: Def::Variant(a, v as u32), vis, origin, ambiguous: false };
                    changed |= self.bind(module, Ns::Type, variant.name, b, pos)?;
                    changed |= self.bind(module, Ns::Value, variant.name, b, pos)?;
                }
            }
            _ => bail!(pos, "cannot glob-import from this"),
        }
        Ok(changed)
    }
    fn is_ancestor(&self, ancestor: u32, mut module: u32) -> bool {
        loop {
            if module == ancestor {
                return true;
            }
            match self.p.modules[module as usize].parent {
                Some(p) => module = p,
                None => return false,
            }
        }
    }
    fn visible(&self, vis: VisScope, from: u32) -> bool {
        match vis {
            VisScope::Public => true,
            VisScope::Within(m) => self.is_ancestor(m, from),
        }
    }
    fn narrower(&self, a: VisScope, b: VisScope) -> VisScope {
        match (a, b) {
            (VisScope::Public, v) | (v, VisScope::Public) => v,
            (VisScope::Within(x), VisScope::Within(y)) => if self.is_ancestor(x, y) { b } else { a },
        }
    }
    /// Adds an imported name to a module table: items beat explicit imports beat globs.
    fn bind(&mut self, module: u32, ns: Ns, name: Symbol, new: Binding, pos: u32) -> Res<bool> {
        let m = &self.p.modules[module as usize];
        let old = if ns == Ns::Type { m.types.get(&name) } else { m.values.get(&name) }.copied();
        let mut new = new;
        if let Some(old) = old {
            match (old.origin, new.origin) {
                (Origin::Item | Origin::Use, Origin::Glob(_)) => return Ok(false),
                (Origin::Glob(_), Origin::Use) => {}
                (Origin::Glob(a), Origin::Glob(b)) if a != b => {
                    if old.ambiguous {
                        return Ok(false);
                    }
                    if old.def == new.def {
                        // The same item twice: keep the wider visibility.
                        if old.vis == new.vis || self.narrower(old.vis, new.vis) == new.vis {
                            return Ok(false);
                        }
                    } else {
                        new = Binding { ambiguous: true, ..old };
                    }
                }
                _ if old.def == new.def => {
                    if old.vis == new.vis && old.ambiguous == new.ambiguous || old.ambiguous {
                        return Ok(false);
                    }
                }
                (Origin::Glob(_), Origin::Glob(_)) => {}
                _ => bail!(pos, "`{}` is defined twice", self.p.names.name(name)),
            }
        }
        let m = &mut self.p.modules[module as usize];
        if ns == Ns::Type { &mut m.types } else { &mut m.values }.insert(name, new);
        Ok(true)
    }

    fn collect_impls(&mut self) -> Res<()> {
        for (module, ty, items) in std::mem::take(&mut self.impls) {
            let self_ty = self.p.resolve_ty(ty, module, None)?;
            let TyKind::Adt(adt) = *self.p.types.kind(self_ty) else {
                bail!(ty.pos, "inherent impls need a struct or enum");
            };
            for item in items {
                let (name, def) = match &item.kind {
                    ItemKind::Fn(f) => (f.name, self.add_fn(f, item.pos, module, Some(self_ty))),
                    ItemKind::Const(c) => (c.name, self.add_const(c, item.pos, module, Some(self_ty))),
                    _ => bail!(item.pos, "unsupported associated item"),
                };
                if self.p.assoc.insert((adt, name), def).is_some() {
                    bail!(item.pos, "associated item `{}` is defined twice", self.p.names.name(name));
                }
            }
        }
        Ok(())
    }
}
