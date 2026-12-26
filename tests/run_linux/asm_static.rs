// What `usdt` makes for each probe (nextest): a static that assembly defines in a section of its own, once for all
// places that name it, and notes for tracing tools, which are no part of what runs.
#![allow(named_asm_labels)]

macro_rules! probe {
    ($count:ident) => {{
        extern "C" {
            static mut probe_counter: u16;
        }
        $count += unsafe { (&raw const probe_counter).read_volatile() };
        if $count > 4 {
            unsafe {
                std::arch::asm!(
                    "990: nop",
                    ".ifndef probe_counter
                        .pushsection .probes, \"aw\", \"progbits\"
                        .weak probe_counter
                        .hidden probe_counter
                    probe_counter:
                        .short 3
                        .type probe_counter, @object
                        .size probe_counter, 2
                        .popsection
                    .endif
                    .pushsection .note.stapsdt, \"\", \"note\"
                        .balign 4
                        .4byte 992f-991f, 994f-993f, 3
                    991: .asciz \"stapsdt\"
                    992: .balign 4
                    993: .8byte 990b
                        .asciz \"at {0}\"
                    994: .balign 4
                        .popsection",
                    in(reg) 1u64,
                )
            }
        }
        unsafe { probe_counter += 1 };
    }};
}

fn main() {
    let mut count = 0;
    probe!(count);
    println!("{count}");
    probe!(count);
    println!("{count}");
}
