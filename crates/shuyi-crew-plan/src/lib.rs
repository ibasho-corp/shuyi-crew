//! Shuyi Crew's planner: from the work items, their footprints and the
//! runs in flight, which items may start together, and in what order.
//!
//! It is pure, as Shuyi Engine's ADR-0187 §2 asks of the planner: no I/O,
//! no clock, no floats, no `HashMap` iteration in an output, and the same
//! plan byte for byte from the same inputs. The program (`shuyi-crew`)
//! reads the files and runs the commands; this crate only decides.
//!
//! Each part of that is checked, by the compiler where it can be:
//!
//! - `#![no_std]`: `std::fs`, `std::net`, `std::process`, `std::env` and
//!   `std::time` don't exist here, and CI builds the crate for a target
//!   without `std`, so no dependency can bring them back;
//! - `clippy::float_arithmetic` is denied below, for arithmetic on a
//!   float whose type is inferred;
//! - `f32` and `f64` are `disallowed-types` in this crate's `clippy.toml`,
//!   for a float written as a type;
//! - the test `tests/no_floats.rs` fails on a float literal or an `f32` or
//!   `f64` token anywhere in `src/`, for a float that is neither.
//!
//! Nothing is planned yet: the planner is the tickets moved here from the
//! engine (3701 onward).

#![no_std]
#![deny(clippy::float_arithmetic)]

extern crate alloc;
