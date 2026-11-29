//! CodexAstraUlt: Original guest execution through the actual loader, HLE kernel,
//! services and PICA path. This bounded probe is not a retail compatibility test.
//!
//! FableOne: Only the authored guests are left: two small original 3DS
//! programs, built here byte by byte, that the runtime's and the app
//! boundary's tests run. The diagnostic probe that used to run them, and the
//! C sources it emitted for the PC pipeline, went with that pipeline.

pub mod fixture;
pub mod homebrew;
