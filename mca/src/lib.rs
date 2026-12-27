//! Estimates how many cycles a piece of x86-64 machine code takes, on several processors at once.
//!
//! The simulation in sim/ is a port of llvm-mca, and the numbers in data/ are LLVM's: see NOTICE. What is added to them:
//! data that goes through memory, SSE beside AVX, pairs of instructions that are joined (program.rs, memory.rs, extra.rs),
//! and bounds beside the simulation (bounds.rs).

pub mod bounds;
pub mod decode;
pub mod elf;
pub mod estimate;
pub mod extra;
pub mod forms;
pub mod loops;
pub mod memory;
pub mod model;
pub mod print;
pub mod program;
pub mod registers;
pub mod sim;
pub mod tables;
