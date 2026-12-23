# `?Sized` and `dyn`: a pointer with metadata

Answers section 6 of core.md, whose three questions are measured below. **[M]** = measured, on arm64 macOS with a prototype that is not merged. The rest is design.

## Decisions
1. A generic body is read as today, with thin pointers to its parameters. It is read a **second time, on demand**, for instances in which a `?Sized` parameter really is unsized. Its pointers are then of open class.
2. Metadata is one `usize` word: a length or the address of a vtable.
3. A vtable is an array of words, as rustc's: drop glue or 0, size, alignment, methods. The first supertrait is a prefix.
4. A method in a vtable has the calling convention of the method itself. The receiver needs no conversion.
5. Conversions follow `CoerceUnsized` and `DispatchFromDyn` of the library, which are lang items. Nothing knows `Box` or `Rc` by name.

## The three questions
| Question | Answer |
|---|---|
| Class depends on bounds | It depends on a set of parameters that is known from the text of the header, before any type of the body is classified: parameters with `?Sized`, and `Self` of a trait without `Self: Sized` |
| Provided methods get slower | Not for sized `Self`: that keeps the first body. The second one costs what the next table says |
| Variables not known to be sized | The body is read again when a pointer was taken for thin and turns out to be fat (done, own commit; `strict` and `safe` work the same way). After 8 readings: "type annotations needed" |

| Run time, one loop over 16 numbers through two trait methods [M] | instructions | cycles |
|---|---|---|
| first body, `T` = struct | 1.68 G | 465 M |
| second body, `T` = `[u64]` | 2.87 G | 470 M |

The second also has a length to load. More instructions but the same time here; a core with less parallelism will show more. rustc -O0 needs 850 M and 837 M cycles.

**How much would be read twice**, as a share of the tokens in bodies, if all such bodies were instantiated unsized [M]: syn 24%, rand 19%, bytes 15%, serde_json 10%, serde 4%, tokio 3%, hashbrown 2%, clap_builder 0.5%. On demand it is only those that occur: in our benchmarks one body at most.

**The prototype** compiles 13 of 15 test programs as rustc does [M]: `&T`, `&mut T`, `*const T` as arguments, results, fields, tuple and array elements, `Option<&T>`, closures and their arguments, fn pointers, provided methods. The two others failed on other gaps (`str` indexed by a range, `str` as an associated type). It costs 0.8% of instructions in r100, 0.4% in k100, 0.5% in r100c and 2.2% for an empty program, untuned. It makes a second body for each instance; the real one is kept per fn, as other generic bodies are.

## Representation
| Type | Representation |
|---|---|
| pointer to `[T]`, `str` | address, length |
| pointer to `dyn A` | address, address of the vtable |
| pointer to a struct with an unsized last field | address, metadata of that field |
| pointer to a `?Sized` parameter, first body | one word |
| the same, second body | open class: in memory, copied and passed by the type of the instance, as values of type `T` are |

- **Places.** `*r` of open type is `F(address, metadata)`, as slices have now. Reborrowing puts the pair back together. The first word is always the address.
- **Two operations** are needed in the second body: read the metadata word of a pointer (0 if it is thin) and write one (nothing if it is thin). The prototype did both with `COPY` through a pair of words.
- **`size_of_val`** is `unit(T) * metadata + fixed(T)` with two constants of the instance for sized types, slices and `str`. For `dyn` and struct tails it is an operation of the instance that reads the vtable.
- **Last field**: address plus offset, same metadata. Behind `dyn` the offset is rounded up to the alignment in the vtable.
- **Drop** of `*r`: glue of the instance with address and metadata; for `dyn` a call through slot 0 if it is not 0.
- **Niches** are those of layout.md: a pair with its niche in the address for references, in the vtable word for `*const dyn A`, none for `*const [T]`. A second body never asks for a layout itself; `FIELD` and the enum operations are resolved in the instance.
- **Matching impls**: `impl<T> A for T` does not match `str`, `impl<T: ?Sized>` does. The matcher must know for each parameter if it is `?Sized`. The prototype without this found two impls for `&str: PartialEq` [M]; the set is there since auto traits (`TImpl.rlx`).

## Vtables
Slots of one pointer each, 4 bytes on wasm32:

| Slot | |
|---|---|
| 0 | drop glue, 0 if nothing is to be dropped |
| 1, 2 | size, alignment |
| 3.. | the first supertrait's slots, recursively, then own methods in order of declaration |
| after those of each further supertrait | the address of its vtable for the same type |

- `&dyn B` to `&dyn A`: nothing to do if `A` is on the chain of first supertraits, else a load. Dropping auto traits: nothing to do.
- Methods that cannot be called on an object (`where Self: Sized`) have no slot.
- One vtable per (type, trait with its arguments), made when first asked for, in read-only data like promoted constants, with relocations. Its methods become instances then. Names and order may not depend on the thread that asks: it is an instance like any other.
- The same relocations are needed when constants hold `&dyn A`, so `ceval` gets them too.

**Receivers.** `&X`, `&mut X` arrive as an address: the caller passes the first word. `Box<Self>`, `Rc<Self>`, `Pin<&mut Self>` are structs with one pointer that is not zero-sized. We pass structs by address, so the address of the fat one also is one of the thin one. `DispatchFromDyn` is checked at the impl and needs no code.
**`self` by value** (`Box<dyn FnOnce()>`): the slot takes the address of the value. Where the type is passed otherwise (scalars, pairs), the slot holds a small shim that loads it.

## The type `dyn A + Send`
- `Tk::Dyn`: one trait with its arguments, the associated types that are given (`Item = u8`), and a sorted set of auto traits. Lifetimes are read and dropped, as everywhere.
- **Selection**: `dyn A: A` holds, also for supertraits and the listed auto traits, if `A` is object safe. An impl cannot be written for it (E0371). `dyn A: Sized` does not hold.
- **Object safety** by rustc's list (`dyn_compatibility.rs`): no `Self: Sized`, no `Self` in supertrait arguments, no associated consts, no generic methods and no `Self` in signatures except as receiver, unless `where Self: Sized`; no generic associated types. Error E0038.
- **Calls** on a known `dyn A`: load the slot, then the indirect call that fn pointers use. In a generic body with `T = dyn A` the instance is a shim that does this.
- Inherent impls on `dyn A` (`dyn Any`, `dyn Error`), by the existing table of owners.

## Coercions
| | |
|---|---|
| Pointer to pointer | `Unsize`: `[T; N]` to `[T]`, `X` to `dyn A`, `dyn B` to `dyn A`, struct by its last field. Answered by the compiler |
| Struct to struct | with an impl of `CoerceUnsized`: the one field that differs is converted, the others are copied |
| In a generic body | an operation "metadata of `T` as `dyn A`", a constant of the instance |

They are tried where references are coerced today, after `unify` would fail. A variable is not coerced: rustc does the same.

## Cost for code that uses none of it
A test if a set is empty for each instance, nothing per expression. The first body is the one of today, byte for byte. At most 1% in r100, r100c and k100, in PGO builds; otherwise I look for the reason first.

## Order
Each is mergeable, with tests against rustc on all three targets.
1. Second body, for `str` and slices; `?Sized` parameters accept them; provided methods on them; matching by `?Sized`. **Built.** No new operations were needed: the two words of an open pointer are put together and taken apart with `COPY` through a pair in memory.
2. Unsized associated types (`Deref::Target`), structs with an unsized last field, casts of raw pointers. **Built.** `Adt.tail` names the type a struct ends in; the size of a value is `PER` times the metadata plus `FIXED`, rounded up. Open pointers are put together where a reference is made (`pack_ref`), not where a value is read: a test in `rv` and `cls` cost 0.8% on r100 although no program there has a second body.
3. `dyn`: type, object safety, vtables, calls, drop, `&dyn`, upcasting. **Built**, in core/src/object.rs, with these choices:
   - `Tk::Dyn(shape, types)`. The shape is a run in `G::shapes`: trait, given associated types, auto traits. The types are a tuple, so that inference and substitution treat them as those of a struct.
   - A call of a trait's fn with `Self = dyn A` *is* the virtual call: the code generator sees that `Self` is an object (`fn_virt`) and loads the slot. Generic bodies need nothing. Only where the address of such a fn is taken a body is made (`pass_on`).
   - A vtable is an ordinary constant with relocations to code, found by (type, trait reference). Slots are numbered per instance (`slots`), as `A<T>` and `A<u8>` may turn out to be the same supertrait; so is the step to the vtable of a supertrait (`intr::UPCAST`).
   - `dyn Fn*`: slot 3 takes the address of the value, calls it and drops it (`FONCE`); slot 4 serves `FnMut` and `Fn`. Closures with captures go in directly, all other callables through a shim (`FSHIM`).
   - Size, alignment and drop of a type that ends in an object are fns of the instance (`with_meta`), called with the metadata.
   - Which traits have objects is checked where the text names the type, once per shape, as soon as the signatures are known (`check_shape`).
4. `Unsize`, `CoerceUnsized`, `DispatchFromDyn`, other types of `self`. **Built**:
   - A bit in `Adt.repr` (`COERCE`) says that a struct has an impl of `CoerceUnsized`; then two of its instances are compared field by field (`differs`), so the impl's bounds need not be solved in bodies.
   - `T: Unsize<U>` as a bound is answered by `G::unsizes`, for known types only. A coercion may rest on such a bound of a parameter (`by_unsize` in `object.rs`).
   - Types of `self` other than `Self`, `&Self`, `&mut Self` are rare: a bit in the name table (`ODD`) sends calls of such methods to `probe`. A struct as receiver is an address, the vtable is the second word there (`cg::AGGR`).
5. `Box<dyn A>`. **Built**; `fmt` comes with the real files of core:
   - `Box<T>` is a struct of the library as in alloc, found by `#[lang = "owned_box"]`. `*b` is not `Deref::deref` but the place behind the pointer (`Fx::unbox`), so it can be moved out of, borrowed in part and written anew.
   - What it owns is tracked like a field, under the path `CONTENT`. `Drop for Box` only frees; while the content is there, `BoxDrop::whole` drops it and then frees.
   - Closures capture the box, not what is behind it, if they move (`Step::Deref`), as rustc does.
   - `Box<dyn FnOnce()>`: a call loads the slot `FONCE`, which takes the address of the value and drops it, and then frees the memory (as `Box<ManuallyDrop<..>>`).
   - Bodies without a type that needs dropping pay little: tracking is on if the text of the program has the word `Box` or a crate has an active `Drop` (3.8% more instructions on r100, 4.9% on k100, only then).

## Risks
- **Two readings must agree** on types and errors. The second only runs if the first passed, and an error in it is a bug of ours. Closures in a body are entered once per reading; the second needs its own.
- **Open class in more places**: patterns on `&T`, and moves out of tuples. A generator like `latefuzz.py` compares sized and unsized instances of the same body.
- **Several second bodies**: with two `?Sized` parameters of which one is sized, the same second body serves; it takes both as open.
- **Code size** of vtables: all methods of a used vtable are compiled, called or not. As in rustc.

## Also to cover
1. **No principal trait**: `dyn Send`, `dyn Send + Sync` have a vtable of three slots. `dyn A + Send` to `dyn Send` keeps the vtable.
2. **`dyn Fn(A) -> B`**, `dyn FnMut`, `Box<dyn FnOnce()>`: a chain of first supertraits like any other, but the impls for closures, fn items and fn pointers are built in, so their slots are made by the compiler. `dyn for<'a> Fn(&'a T)` is the same type as without lifetimes.
3. **wasm**: slots of fns hold indices of the table. Index 0 stays unused, it means "no drop glue". `call_indirect` checks the type, so a shim goes into the slot where the signature of the instance is another one.
4. **`Option<&dyn A>`** as layout.md says, by its table and not by code of its own.
5. **Hidden types**: from `impl Trait` to `dyn A`, also across crates. The vtable is that of the hidden type.
6. **The class of a slot** is that of the trait's signature, whatever bounds or late lifetimes the method of the impl has.
7. **Recursion through second bodies** (a provided method that calls itself with `&&Self`) ends at the limit with an error, as other instances do.
8. **Object safety** is checked where the type is written and at the coercion, as rustc does.

The rule for receivers is in one function: that structs are passed by address may change when small ones travel in registers.
The limit of 1% is for all five steps together. `latefuzz.py` is extended with each: sized and unsized instances of one body; random traits, supertraits and impls.

Arguments without a size (`unsized_fn_params`) are passed as their place, see `Fx::unsz`. Not in this design: `dyn*`, other unsized locals, `async` in objects, arbitrary `Receiver` types.
