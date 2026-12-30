//! The place of a crate behind those that it may use.
use super::{builtin::builtin, has_other_checks, Plan};
use crate::{
    side::DefinedIn,
    drive::Job,
    glob::*,
    image::{self, Crate},
    inside, lex, mac, opt, opts, pm, pre, prelude_of, project,
};
use std::sync::atomic::Ordering::*;

/// Puts the crate behind those that it may use, `job.base`: its root module, its name and settings, and the names of
/// the others in it.
pub(super) fn enter(g: &G, job: &Job, plan: &Plan, at: image::Free) {
    let o = job.o;
    match &job.base {
        None => builtin(g),
        Some(b) if job.prev.is_some() => project::enter(job.prev.as_deref().unwrap(), g, b),
        Some(b) => b.load(g).unwrap_or_else(|e| fail(0, format!("cannot read `{}`: {e}", b.path))),
    }
    let foreign = pm::enter(g, &job.procs);
    g.mac
        .procs
        .put(!job.procs.is_empty() || job.externs.iter().any(|(_, id)| pm::reached_from(g, *id)));
    if g.mac.procs.peek() {
        g.note_foreign();
    }
    *g.base.get_mut() = first_own(g, job, at);
    if g.objs.len() == 0 {
        g.objs.push(ToldRef::new(Some(Box::leak(Box::new(Obj {
            unset: vec![],
            bytes: vec![],
            relocs: vec![],
            align: 1,
            cst: false,
            own: None,
            var: false,
            val: false,
        })))));
    }

    usable_code(g, job, plan);
    let (root, dollar) = own_names(g, job);
    check_conflicts(g, job.o);
    let own = own_crate(g, job, plan, root, dollar);
    g.crates.get_mut().push(own);
    if !plan.making {
        g.old.get_mut().odd = with_other_checks(g, root);
    }

    name_externs(g, job, foreign);
    g.others
        .put(plan.making || !g.only_std() || !g.crates.last().unwrap().externs.is_empty() || !job.procs.is_empty());
    g.staged.put(
        if g.crates
            .iter()
            .any(|c| c.root >= g.old.modules && c.root != root && c.feats.has(Feature::StagedApi))
        {
            root
        } else {
            g.old.modules
        },
    );
    g.e15.tell((o.edition == "2015", g.crates.iter().any(|c| c.edition == "2015")));
    if job.base.is_some() && g.has_our_core() {
        prelude_of(g, &o.edition);
    }
    if job.base.is_some() {
        *g.mac.log.get_mut() = vec![(g.base.tok, 0), (g.base.xtok, 0)];
    }
}

/// Which code of the images may be used.
fn usable_code(g: &G, job: &Job, plan: &Plan) {
    let o = job.o;
    g.old.get_mut().making = plan.making;
    if plan.making {
        g.old.get_mut().modules = ModId::at(u32::MAX);
    }
    // No code of an image fits if the program is made otherwise.
    let bare = job.base.as_ref().is_some_and(|b| b.bare());
    if if plan.making {
        g.opt.has(opt::WRAP) != bare || g.ub == bare
    } else {
        has_other_checks(o, bare)
    } {
        g.old.mask.fetch_or(pre::CHECKS, Relaxed);
    }
    if !o.pre || !o.loud {
        g.old.mask.fetch_or(pre::ALL, Relaxed);
    }
}

/// Makes the root module, and names it where macros and other crates look. Gives it, and the name of `$crate`.
fn own_names(g: &G, job: &Job) -> (ModId, u32) {
    let o = job.o;
    let root = g.modules.push(Module::default());
    g.root.put(root);
    // Core is the first crate of all.
    if o.lib && o.name == "core" && job.base.is_none() {
        g.core.set(ModuleRun::from(root));
        g.names.get_mut().reserve(1);
        g.names.set(ModId::TOP, lex::s::CORE, 0, root.def());
    }
    if inside() && job.base.is_some() && matches!(&o.name[..], "alloc" | "std") {
        g.names.get_mut().reserve(1);
        g.names.set(ModId::TOP, g.sym_of(&o.name, false), 0, root.def());
    }
    // Macros of the crate say `$crate`; that is a name above all crates.
    let dollar = g.new_text(b"$crate");
    g.names.get_mut().reserve(64 + job.externs.len()); // also for the macros of `core`
    g.names.set(ModId::TOP, dollar, 0, root.def());
    (root, dollar)
}

/// Can the crate stand on these others?
fn check_conflicts(g: &G, o: &opts::Opts) {
    if o.lib && g.crates.iter().any(|c| (&c.name, &c.metadata) == (&o.name, &o.metadata)) {
        fail(
            0,
            format!(
                "the current crate is indistinguishable from one of its dependencies: it has the same \
                        crate-name `{}` and was compiled with the same `-C metadata` arguments, so this will result \
                        in symbol conflicts between the two",
                o.name
            ),
        );
    }
    if !o.lib && g.unwind {
        if let Some(c) = g
            .crates
            .iter()
            .rev()
            .take_while(|c| c.name != "std")
            .find(|c| c.has("panic=\"abort\""))
        {
            fail(
                0,
                format!(
                    "the crate `{}` requires panic strategy `abort` which is incompatible with this \
                            crate's strategy of `unwind`",
                    c.name
                ),
            );
        }
    }
}

/// What others see of the crate.
fn own_crate(g: &G, job: &Job, plan: &Plan, root: ModId, dollar: u32) -> Crate {
    let o = job.o;
    let mut cfgs = o.cfgs.clone();
    if !job.trusted() {
        cfgs.splice(
            0..0,
            g.target.cfgs(
                o.asserts && !plan.making,
                !g.opt.has(opt::WRAP) && !plan.making,
                g.ub && !plan.making,
                g.unwind,
                &o.features,
            ),
        );
    }
    Crate {
        id: 0,
        name: o.name.clone(),
        metadata: o.metadata.clone(),
        edition: o.edition.clone(),
        cfgs: cfgs.iter().flat_map(|c| [c, "\0"]).collect::<String>().leak(),
        outer: o.outer,
        remap: o.remap.clone(),
        externs: job.externs.clone(),
        root,
        dollar,
        tok: g.base.tok,
        xtok: g.base.xtok,
        libs: o.libs.clone(),
        procs: job.procs.iter().map(|p| (p.name.clone(), p.path.clone())).collect(),
        vars: if inside() || job.procs.is_empty() && g.crates.iter().all(|c| c.procs.is_empty()) {
            String::new()
        } else {
            pm::vars(&g)
        },
        feats: Default::default(),
        named: "",
        limit: 0,
        params: 0,
    }
}

/// The crates, by their roots, that were compiled with other checks than this one.
fn with_other_checks(g: &G, root: ModId) -> Vec<(ModId, pre::Other)> {
    g.crates
        .iter()
        .filter(|c| c.root != root && !g.in_lib(c.root))
        .map(|c| {
            let other = pre::Other {
                ub: c.has("ub_checks") != g.ub,
                overflow: c.has("overflow_checks") == g.opt.has(opt::WRAP),
            };
            (c.root, other)
        })
        .filter(|x| x.1 != Default::default())
        .collect()
}

/// Where what this crate declares begins in each table: behind what is there now.
fn first_own(g: &G, job: &Job, at: image::Free) -> image::Base {
    let n = |l: usize| l as u32;
    let base = image::Base {
        fns: FnId::at(n(g.fns.len())),
        consts: ConstId::at(n(g.consts.len())),
        adts: AdtId::at(n(g.adts.len())),
        aliases: AliasId::at(n(g.aliases.len())),
        traits: TraitId::at(n(g.traits.len())),
        timpls: TImplId::at(n(g.timpls.len())),
        impls: WrittenId::at(n(g.lib_impls.len())),
        tys: n(g.tys.len()),
        atys: ATyId::at(n(g.atys.len())),
        bounds: BoundId::at(n(g.bounds.len())),
        macs: n(g.mac.list.len()),
        objs: n(g.objs.len()).max(1),
        insts: n(g.insts.len()),
        clos: CloId::at(n(g.clos.len())),
        kinsts: KInstId::at(n(g.kinsts.len())),
        tok: at.toks as u32,
        // In a project the pieces of a crate lie between those of others: `G::mine` knows which are its own.
        xtok: g.mac.space.mark(),
        dr: match job.prev.as_deref() {
            Some(_) => g.mayd.peek(),
            None => job.base.as_ref().is_some_and(|b| b.drops()),
        },
    };
    match job.prev.as_deref() {
        None => base,
        // All crates of a project add to these tables at once: what is of the library is below its own numbers.
        Some(old) => {
            let old = &*old.base;
            image::Base {
                insts: old.insts,
                objs: old.objs,
                clos: old.clos,
                kinsts: old.kinsts,
                tys: old.tys,
                ..base
            }
        }
    }
}

/// Names the crates of `--extern` in the root module. `foreign`: the modules with the macros of `job.procs`.
fn name_externs(g: &G, job: &Job, foreign: Vec<ModId>) {
    let root = g.root.peek();
    for (n, id) in &g.crates.last().unwrap().externs {
        if job.o.no_prelude.contains(n) {
            continue;
        }
        let m = g.crates.iter().find(|c| c.id == *id).unwrap().root;
        g.names.set(root, EXT | g.sym_of(n, false), 0, m.def());
    }
    g.names.get_mut().reserve(foreign.len());
    for (p, m) in job.procs.iter().zip(foreign) {
        // It takes the place of the one in `proc_macro`, which has no rules.
        if p.name == "<quote>" {
            let q = mac::MACSYM | g.sym_of("quote", false);
            if let Some(c) = g.crates.iter().find(|c| c.name == "proc_macro" && c.metadata == "std") {
                let x = g.names.get(m, q).ty;
                g.names.set(c.root, q, 0, x);
                // The traits of that crate are in scope where it calls methods.
                g.mac_of(di(x)).set_defined_in(DefinedIn::Module(c.root));
            }
            continue;
        }
        g.names.set(root, EXT | g.sym_of(&p.name, false), 0, m.def());
    }
}
