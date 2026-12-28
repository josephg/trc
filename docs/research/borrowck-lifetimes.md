# Lifetimes of signatures and types (step 2 of the borrow checker)

> **The first borrow checker, which this describes, was deleted on 28 December 2026**; a new one is designed. The last commit with it is tagged
> `borrowck-first`. Of the files `lay.rs`, `lifetimes.rs`, `said.rs` and `slots.rs` are left, as far as they find out which lifetimes a
> pointer to a fn or an object binds: that makes different types. The questions and rules here still hold for who builds the next one.

A design, written before it is built. 25 December 2026. What is a guess says so.

## In short

- The numbers of types stay without lifetimes. The checker gives a type a flat **list of lifetimes** beside its number, one for each place of the type where one can stand.
- The lists come from the text of signatures, fields and impls, each read once and kept. The main pass is not asked for anything new there.
- What the main pass must add is **which value goes where**: the trail knows today what happens to places, not where a value comes from.
- `for<'a> fn(&'a T)` and `fn(&'x T)` **become different types in the main pass**, by a mark at the end of the list that a fn pointer or `dyn` type has already.
  Without a mark nothing is bound.

## A type and its lifetimes

`slots(Ty)`: in how many places a lifetime can stand, in the order of a walk over the type. Kept per type.

| type | slots |
|---|---|
| `&T`, `&mut T` | one, then those of `T` |
| struct, enum | its own lifetime parameters, then those of its type arguments |
| tuple, array, slice, `*T` | those of what is in it |
| `T`, a parameter | none; bounds `T: 'a` are kept apart |
| `<T as Tr<'a>>::Item`, not known further | those of its arguments |
| `dyn Tr<'a, U> + 'b` | the bound `'b`, `'a`, those of `U` and of the associated types that are named |
| `fn(A) -> B` | those of `A` and `B`; bound ones are written as such, `BOUND + i` |
| closure | those of what it captures, then those of its signature |
| `impl Trait` | those of the arguments that it captures |

The value of an expression then is a type and a list of numbers of lifetimes, `&'1 Vec<&'2 u8>` = `(Ty, [1, 2])`. Two lists for the same type have the same length and the same meaning at
each place, so nothing walks over types when values are compared:

    sub(a, b, place): for each slot i, by the variance of slot i:  a[i] -> b[i],  or b[i] -> a[i],  or both

The variance of the slots is kept per type as well. For parameters of structs and enums it is the usual fixed point over the fields, made when it is first needed.
A type without slots, which is most of them, is skipped by one look at a flag. That is what keeps the log small.

## Signatures as patterns

A signature, field or impl header is read once into a list of these:

    Region(k)      the lifetime parameter k; each one that was left out has a k of its own, by the rules of elision; `'static` is 0
    Param(i)       all lifetimes of what stands for the type parameter i
    Proj(item, ..) an associated type, with the patterns of its arguments

For a call the main pass knows the type arguments. Their slots get new lifetimes, each `k` gets a new one, and writing out the pattern gives the lists of all parameters and of the result.
No type is walked there either. `fn f<'a, T>(x: &'a Vec<T>) -> Option<&'a T>` is `[R1, P0] -> [R1, P0]`.

**Reading the text.** A type knows no lifetimes, and the text does not have the places of the type as it is in the end: `type P<'a> = &'a (u8, &'a u8)` names one lifetime for two places,
and `Self::Item` none at all. So it goes in two steps:
1. The reader of types that the main pass has already (`Fx::ty_unsized`) writes a **tree** in the form of the text (said.rs): which lifetimes stand there, and what an alias, `Self`, an associated type or an object is given.
   Bounds are written as demands (`Demand`), each with a tree of its own and the names of its `for<..>`.
2. Where a list is wanted, type and tree are walked together (lay.rs). At an alias the walk goes on in the tree of the alias, at `Self` in that of the header, at an associated type in that of the impl that is chosen.
   So these are put in, and no text is looked for a second time.

Signatures, the headers of impls with their bounds, associated types, aliases and defaults are read that way. Fields, constants, what a trait declares, and types in bodies still go the way of before: the same
reader writes the list itself while it reads (`Slots::rec`, lifetimes.rs), and what the text leaves out is looked for elsewhere. That was where the faults were, and it goes step by step.
`-C borrowck=both` reads signatures and impls in both ways and tells where they differ (both.rs); `-C borrowck=text` checks by the old way. What cannot be laid out makes the body undecided, with the reason.

**Associated types.** The part without a prototype. With flat lists it becomes simple in the usual case. Selection says which impl it is and with which type arguments (`Sel`). The header of the impl
is a pattern too. Laid beside the list of the concrete type, `Region(k)` takes one lifetime, and `Param(i)` takes as many as its type has slots. If something is met twice, both must be equal.
Then the pattern of the associated type is written out with that: `impl<'a, T> Iterator for Iter<'a, T> { type Item = &'a T; }` with `Iter<'7, &'8 u8>` gives `&'7 &'8 u8`. Special cases:
- `T: Iterator<Item = &'a u8>` and other bounds in scope: the same with the text of the bound.
- `Fn(A) -> B` of closures, fns and pointers: from their signature.
- what the compiler answers without an impl (coroutines, `Pointee`, ..): new lifetimes, tied both ways to all lifetimes of the arguments. That may reject too much. Such places are counted (`-C borrowck=show`).

## Bounds

For each fn: `'a: 'b`, `T: 'a`, and those that follow from the types in its signature (`&'a &'b T` gives `'b: 'a`, `&'a T` gives `T: 'a`, and the bounds of a struct that is named).
In its own body these are known. At a call they are demanded: `'a: 'b` is a relation at the place of the call, `T: 'a` one for each lifetime in `T`.
If `T` is a parameter itself, it is a question kept for the end: may `T` hold something shorter than what flows into `'a`? That is E0309 and E0310, mostly from `Box<dyn Tr>`.

## Values: what the trail has to say more

Today: `Use x`, `Let y`. Needed: "`y` gets the value of `x`". The operand that is pending may be a place, as now, or a **value**: a node of the kind `Temp` that a call, a `&`, a struct expression and so on has made.
Whoever takes the operand says where it goes: into a variable, a field, an argument, the result.

| event | what it adds |
|---|---|
| `Call f, types -> value`, `Arg i <- operand` | the callee with its type arguments; also for operators, `Deref`, `Index`, `?`, `for`, formatting |
| `Make -> value`, `Part i <- operand` | struct, tuple, array and enum expressions, by field |
| `Join <- operand` | arms, blocks and `break` that give a value |
| `Ret <- operand` | also the end of a body |
| `As -> value` | a cast or coercion that changes the type: a fn to a pointer, something to `dyn` |
| `Told ty` | a type that the text gives, if it names a lifetime |

Only values whose type can have slots are noted. A type that is still open counts as one that can; it is looked at again when the body is done.
A temporary that carries a loan is a variable for the solver, with its uses, as the lab demands.

## Loans that go a long way

Tests of valid programs do not show where a loan is lost on its way, so `tools/loanfuzz.py` makes programs whose loans go through closures, adaptors, `impl Trait`, async blocks, objects
and fields before they count, and rustc judges them (nightly with `-Zpolonius=next`, or 1.100.1 with `--nll`). `tests/loans/ways.txt` keeps what it found, with the verdicts of rustc.
What it needed:

- An `impl Trait` and the future of an async fn have two slots of their own: one for all that it captures, one for the lifetimes in its associated types. Both are invariant, and its drop uses
  them. Of several captured lifetimes nothing is said: a miss rather than a false error. An impl for a type with an `impl Trait` in it is chosen by the inference (`Fx::impl_for`), as `G::select`
  does not know its associated types.
- What a closure captures goes into it where it is made (`K::ClosureEnd`), each closure for itself. A pointer that it makes to a place outside goes to its result (`Inner::lent`), and that is
  outside of the closure. An `async move` block owns what it captures: that ends with the block (`Graph::keeps`).
- The drop of a closure uses what it has captured if the drop of each of these does; there is one lifetime for all, so with others among them nothing is said. An async block that holds
  something to be dropped at some `.await` uses all, as in rustc.
- `x = value` drops what was in `x`: a use of its lifetimes, also in the next round of a loop, but not of those of the new value.
- `.await` has an event (`K::Item` with 1), and an object says the associated types that are written in its type.
- Constructors of tuple structs and fn items given as callbacks have signatures as other fns.
- An `impl Trait + 'static`, or `for<'a> Tr<'a>` with `trait Tr<'a>: 'a`, keeps nothing of what it captures alive.
- `G::select` must never be asked for an auto trait or one that the compiler answers itself (`G::is_auto`): it keeps "no impl" as the answer for all, and code generation then finds no `Drop`.

What is still accepted wrongly, from 3,600 fns (6 of 1,913 that rustc rejects): what a `move` closure owns and lends to its result when it is called once (`s.spawn(move || w.as_ref().unwrap())`, E0515), a
`&mut` that it has captured and gives away (E0507), a value without a name that goes through two calls (`Edit { r }.short()`, E0716), and in a loop a loan that an adaptor holds in `l` of the round before.

## Checks of a body

1. Lifetimes of the signature are *universal*. If one flows into another and no bound allows it: "lifetime may not live long enough" (or E0521, E0621). This needs no places and no solver: a search
   from each universal lifetime along the relations, and only if something flows into a universal one at all. So a fn whose result has no lifetime and whose parameters have no `&mut` with one inside costs nothing here.
2. Step 3 adds loans and the solver. The relations, with their place and direction, are the same.

**Closures.** A closure is checked first, with the lifetimes outside it as universal ones. Relations that it needs between those become relations in the fn around it, at the place where the closure stands. rustc does the same
(`ClosureRegionRequirements`).

**Higher-ranked.** To call a value of type `for<'a> fn(..)`, each bound lifetime gets a new one. When it is made another such type, those bound on the wanted side become universal ones of which nothing is known, those on
the other side new ones; then `sub` as always. A flow out of such an unknown lifetime is "implementation is not general enough" or a mismatch (E0308). `where for<'a> ..` is proved the same way: `where-clauses/where-for-self-2`.

## Checks of items

Without bodies, on patterns alone: a method of an impl against the one of the trait (E0195, and mismatches of lifetimes), types whose bounds do not hold (E0491, E0309, E0310, E0478), and hidden types of `impl Trait` that hold a lifetime
which is not captured (E0700). They come last in this step, each a small fn on what is there by then.

`formed.rs` looks at the fields of structs and enums and at the associated types of impls: does the type there ask for something that is not known (E0309, E0310, E0478, E0491), and does it live as long as the trait says of its item (E0477)?
In a field only what has to live for ever counts; the rest rustc adds to the struct by itself. What a type asks for is `Fx::implied`, the same that a signature may assume.

**Not checked yet**, with tests of rustc that need it:
- A fn that becomes a `fn(_) -> _` (`nll/mir_check_cast_*`), and what the type of a fn item implies (`wf/wf-fn-def-check-sig-*`).
- Bounds that an object has to fulfil: `dyn Wedding<'kiss> + 'SnowWhite` (E0478).
- Lifetimes in what a coroutine is resumed with, and in types behind `type X = impl Tr`.

## "Implementation is not general enough"

*How rustc 1.100.1 decides.* It has two places. When it chooses an impl it takes the lifetimes as equal and looks only whether a bound one leaks (`leak_check`), which gives errors of type checking. The rest is left to the borrow checker
(`relate_tys.rs`, `handle_placeholders.rs`): for `for<'a> T: Foo<'a>` each `'a` becomes a *placeholder*, a lifetime that nothing is known of. What the impl takes (its header and its `where`s, and those of the impls that these need) becomes relations
with it. Then two rules decide:
- What a placeholder has to outlive must be itself. Anything else is this error: `impl Foo<&'static u8> for X` with `for<'a> X: Foo<&'a u8>`, or `impl<'a> Foo<(&'a u8, &'a u8)>` with two bound ones.
- What has to outlive a placeholder is not in its scope, so it has to be `'static`: that may be an ordinary "lifetime may not live long enough" somewhere else.

*Closures* are the most frequent case. A closure is for any lifetime where its own text has a `&` or `'_` in a parameter, or where the place it goes to says so while it is read (an argument of a fn with the bound `F: Fn(&u8)`). If neither is so, as in
`let f = |_| (); thing(f)`, each lifetime in its parameters is a single one, and `for<'a> F: Fn(&'a u8)` fails by the first rule.

*What we have.* Bound lifetimes are numbers above `BOUND` in the bounds of a signature (`Ask`), what a bound of the caller gives is compared with them (`for_any_life`), and `closure_as` gives a closure one fresh lifetime for each bound one. Missing are
the placeholders for impls, and whether a closure was told its type.

*What is built.* `general.rs`: for a bound with bound lifetimes that a call has to fulfil, a placeholder for each, the impl that the main pass finds, and its header as relations; then the same for the `where`s of that impl, up to a depth. The rules above are
applied to that small graph alone. If anything in it is not known (an associated type, a parameter that only a bound tells), nothing is said.

## Is `for<'a> fn(&'a T)` another type than `fn(&'x T)`?

**Yes, in the main pass.** `TypeId` must tell them apart, or safe code gets a dangling reference (`lifetimes/any-lifetime-escape-higher-rank`), so the checker alone cannot be enough.

*How* (`core/src/slots.rs`). A fn pointer and an object have a mark: the slots within them that hold a lifetime which is bound right there, and which of the bound ones each holds, numbered as they turn up, so names do not count.
In `for<'a> fn(&'a u8, fn(&u8, &'a u8))` the outer mark has the first slot and the third, the inner one that between them. So what is taken out of such a type is an ordinary type, and a call needs no care. No mark means that nothing is bound,
as in `fn(&'static u8)`: after rustc's erasure all free lifetimes are alike. That way round, an alias, `Self` or the type for a parameter, which can only bring free ones, needs no mark either.
The mark comes from the text alone, so it is the same for every `-j` and in every crate. Where a type comes in for a parameter, the slots behind it in the same argument move (`mark_with`).
For a pointer made of a fn item whose type nothing says, the signature is read again (`sig_mark`): only lifetimes from its own `<..>` that its parameters name are bound.

*Types that differ only in marks* are often still compatible: a `for<'a> fn(&'a u8)` may be used as a `fn(&'x u8)`. So where the main pass finds two types unequal, and only then, it compares once more without marks, and accepts. Whether it is right, the
checker decides. This second look is behind a flag that is set when the first type with a mark is made.

*Where types are looked up, marks always count*: there rustc asks for the same type, not for a subtype. A type of inference that took one form keeps it, and the other form is then only a coercion from or to it. One test for each, to be written with the marks:

| place | test |
|---|---|
| choice of an impl | two impls of one trait, for `for<'a> fn(&'a u8)` and for `fn(&'static u8)`: each value calls its own |
| `TypeId`, `type_name` | the four tests that run wrongly now |
| instance of a generic fn | `id::<T>()` that returns `TypeId::of::<T>()`, for both types in one program |
| the table of equal types | both types in one tuple, one as `Vec<_>`, one as `Option<_>` |
| inference | `let mut v = vec![]; v.push(a); v.push(b);` with `TypeId` of the element asked afterwards, in both orders |

*What it costs.* The code of both is shared: instances are chosen without marks, except for fns that ask for `TypeId` or the name of a type, and those are rare. Programs without such types pay a test when a fn pointer type is read, and one where two types do not
fit, which is an error or a coercion anyway. Not measured; I expect nothing that can be seen in instructions. In 1.2 million lines of crates a rough search finds 118 `for<'..>` and 32 fn pointer types with references.

*Tests.* That decides the four that run wrongly now. The about 25 about higher-ranked types need the checker as well.

## In doubt

Two aims pull against each other: a valid program must not be rejected, and under Polonius a relation that is missing can lose a use after free. The rule: what is not known is added as a relation or a use, and counted by name in `show`.
If one of the 256 crates, 278 trees or the valid programs of `borrowfuzz.py` is rejected by that, the case is worked out until it is known. Only if that is not possible is it let through, with a note here.

## What the solver demands

Polonius accepts more than NLL, so a gap in what it is told is a use after free that nobody reports. Each demand has a test that must fail if the rule is broken. The tests are programs that rustc rejects,
to be written before the code. The front end is also broken on purpose, one rule at a time, to see that one of them notices.

| demand | rule | tests (`tests/reject_borrowck/`) |
|---|---|---|
| (a) all lifetimes in the type of a live variable are in use | a use of a variable is a use of every slot of its type; `impl Trait` has the slots of all it captures; an associated type that is not known further has those of its arguments; an open type is looked at when the body is done | `use_hidden_impl`, `use_hidden_assoc`, `use_dyn_bound`, `use_open_type` |
| (b) a drop uses all lifetimes its destructor can reach | a drop is a use of every slot, except those that `#[may_dangle]` or a type without drop glue excludes | `drop_reaches_field`, `drop_reaches_param`, `drop_dyn`, `drop_temp_at_end` |
| (c) no relation or conflict missing, no new value or kill unless certain | relations by slot and variance, unknown variance counts as both ways; a new value only for a whole variable, a kill only for a place without index or deref of a shared pointer | `invariant_cell`, `invariant_mut`, `kill_index`, `kill_field_only`, `relation_through_call` |
| (d) a temporary that carries a loan is a variable | every value whose type has slots gets a number, its uses are told by whoever takes it | `temp_in_call`, `temp_in_match`, `temp_in_tail`, `temp_two_phase` |

**In doubt, as it is built.** The check of signatures alone must not reject a valid program, so what is not known has no relations there (`UNKNOWN`), and `Lives::lost` counts these places; `-C borrowck=show` prints the
number per body. In the 258 crates it is 2,720 places in 1,838 of 24,849 bodies (7 %), most in deranged and typenum (results of operators that are associated types), winnow (parsers that are `impl Fn`) and zerocopy. For the
solver this is the wrong side: there a body with lost places has to count each such lifetime as one that is in use and is related both ways, and the number says how many bodies that concerns.

**Closures.** One of which only `FnOnce` is asked gives away what it holds; any other has it only for the time of a call. A lifetime that the text of a closure leaves open is any one: where the bound asks for one from
outside, that is a new lifetime at that place (`for_one`). If the bound gave the parameter its type, it is that one lifetime from outside.

**Defaults.** A type argument that is left out has the lifetimes of its default, in terms of the arguments before it (`record_defaults`): `Iter<'a, K, V>` with `M = Map<K, V>` and a field `&'a M` says that `K: 'a`.

**Before the code of associated types**, tests of both kinds, valid and invalid, checked with rustc: an associated type through two impls, one that stays unknown in a generic fn, one with a lifetime of its own (`type Item<'a>`), one whose impl
names a lifetime twice, `impl Trait` that captures by default in edition 2024, only what is named before that, with `use<..>`, and one that hides an associated type.

## Order of work

1. Types with their lists: slots, variance, patterns out of the text. Test: print them for all fns of the library and of the crates, and compare with what rustc prints of signatures.
2. Values in the trail; calls, fields, results; the first check. Tests in `lifetimes/`, `regions/`, `nll/`.
3. Associated types, closures, higher-ranked types, the marks.
4. Checks of items.

## What it costs

Checker on against off, 25 December 2026, commit 1e6343ec, without loans. Times are medians of 41 runs on the machine for timings. My guess for step 2 before it was built was 3 to 6 % on r100; that was wrong.

| program | instructions | time, all threads | time, one thread |
|---|---|---|---|
| r100 | +17.3 % | 22.9 to 26.6 ms, +16 % | +23 % |
| k100 | +21.8 % | 17.8 to 21.2 ms, +19 % | +27 % |
| n100l | +16.8 % | 94.4 to 107.6 ms, +14 % | +20 % |

The check of moves alone, before this step, cost 12.0, 16.6 and 4.1 % in instructions.

**Where the 83 million of r100 go** (samples of several runs, each number good to one or two million; the parts were measured in different runs):

| part | M |
|---|---|
| main pass: the hooks that write the trail (`coerce_said`, `index_said`, `tl_recv`, `tl_deref`, `tl_called`, `step`, `tl_var`, ..), none above 5 | about 38 |
| is the body calm (`calm.rs`): the walk over the events 3, `known_sig` 3 to 7, `shrinks` 2, `about` 1; the 175 bodies looked at in full 3 | 14 to 18 |
| is the body straight (`straight.rs`) | 12 |
| the types of the places (`Maker::types`): `about` 4, the rest is spread | 11 |
| memory of `Spare` and `Trail`, cleared and given back per body | 3 |

r100 has 7,135 bodies and 205,000 events (before calls without lifetimes were left out): 29 events each, a call or a value given in every third.

**What brought it down** from +112 % on r100: readers of signatures that are kept instead of made anew (to +60 %), `calm.rs` (to +26 %), calls whose signature asks for nothing need not read it (to +23 %), `straight.rs` (to +18.5 %),
calls through which no lifetime goes are not recorded (to +17.3 %).

**With loans, and after the round on speed** (26 December 2026, on the Mac, against the same compiler with `-C borrowck=no`):

| program | instructions before | after | time, one thread | time, all threads |
|---|---|---|---|---|
| r100 | +39.5 % | +25.5 % | +31 % | +14 % |
| k100 | +42.0 % | +29.3 % | +32 % | +16 % |
| n100 | +30.6 % | +25.3 % | +28 % | +14 % |
| r1m | +40.6 % | +25.7 % | +31 % | +20 % |

Instructions are the least of 3 runs on one thread, times the median of 25. Time grows by more than instructions do, as before.

What helped: one walk over the events for all short looks; a loan that a call uses only while it runs is not written (`tl_lent_for`); no `Param` for the fn itself, and nothing kept of what comes before the first loan;
the memory of `Maker` is used again for the next body. What did not: a list of variables that are named again, rules for calm bodies by their single lifetime or by constructors (no gain), no event for reads of numbers (+2 %, the test costs more
than the event), and calling closures calm (it missed errors, e.g. a closure given to `thread::spawn`).

**What it would take to go further.** 80 % of the bodies of r100, k100 and r1m have no loan, and only 38 % of the events; the others hold 60 %. Only 84 bodies of k100 and 169 of r100 get the full check, for many different reasons, so
there is no case left that is worth a rule of its own. In k100 all of it takes about 14 of 64 ms:

- Writing the log, 4.4 ms: spread over all hooks of the main pass. Less only with a smaller `Ev` (20 bytes) and `Place` (36), or with places made when a loan first asks for them.
- The short looks, 5.3 ms, and the types of the places, 1.4 ms: they read each event once. Less only with fewer events.
- Lifetimes of signatures, most of 1.4 ms: some 240 signatures are read again in each run. Kept in the images of the library they would cost nearly nothing. This is the clearest next step: about 2 % of k100, for a new table in the image.
- The solver, 0.5 ms, and the relations, 0.4 ms: nothing to win. In n100 the relations between lifetimes (18 of the 50 ms after the main pass) and the look for risky loans (11 ms) are the largest parts.

## Short looks

Most bodies cannot have an error, and two looks at the trail show that. Both are only allowed to err to one side. With `-C borrowck=show` the full check runs too, and says `WRONG:` if it finds what the short look has ruled out.

- **Calm** (`calm.rs`): no lifetime of the signature is asked to outlive another one or `'static`. The parameters may be shortened in all their lifetimes and the result has none, or all is known to outlive what it goes to; nothing in
  the body names a lifetime, holds an object, or calls a fn that asks for `'static`. Bodies with closures are never calm.
- **Straight** (`straight.rs`): nothing is touched after it was moved or before it has a value, and all that is changed may be changed. Arms of `if` and `match` are kept apart, a loop counts as run twice. No graph is made for these.

In r100 and k100 all bodies are straight, and all but 175 and 172 of those with lifetimes are calm. In n100l 3,346 of 33,860 are not straight, and 4,819 of 20,845 not calm.
