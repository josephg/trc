# Messages: what is known goes with the error

An error is found where the compiler knows most about it: which value it is about, what that is for, and who asked. An
error that carries no more than a token and a text loses this, and each kind of message works it out again from the text
of the program (spans.rs, requires.rs, around.rs). That is dear, wrong in places, and silent when it fails. So:

1. **Who finds an error says what it knows**, as data in `CompileError::more`, not as words:
   - *the value*: the token where it begins, and how far it goes;
   - *what it is for*: an argument (which one, of which fn), an operand, the first value of a variable, a field, a result;
   - *who asked*: the chain from what failed up to the bound that was written. `Unmet` has it: the trait and type that
     lack something, then a `Step` for each impl that needs it to hold and for each type that holds one that lacks it.
2. **The words are made at the end**, by report.rs and what it calls, from these data. What rustc says depends on the
   whole of them: it hides repeated steps of a chain, tells `Option<N>: Clone` instead of `N: Clone` where a `&` would
   do, and marks the inner value that lacks the trait.
3. **A correct program pays nothing**: the data are put together in the cold fn that raises the error. A body is read a
   second time to tell all of its errors (recover.rs, `Fx::telling`); what costs time to find out is found out there.
   recover.rs knows an error by its place and code, so these must be the same in both readings: what is only to be
   marked goes into `More::begins`.
4. **The text is asked last**, for what only the text says: where a bound or a field is written. Two things to know:
   a wrong type in a declaration is replaced by tokens of its own, so read names with `G::original`; and a question
   about wrong text raises an error itself, so ask within `unless_wrong`.
5. **What is left out is not silent**: `DERUST_DROPPED=1` says what was dropped, where and why.

Of rustc's code the order and conditions of its notes are followed (MIT or Apache-2.0): `note_obligation_cause_code` for
the chain, `report_similar_impl_candidates` for other impls, `suggest_add_reference_to_arg` for the `&`.
