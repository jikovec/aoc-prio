//! Standard-library infrastructure for independently executable Advent of Code puzzles.
//!
//! Use [`day`] to register parsers and solvers, [`project`] for repository tooling,
//! and the other modules independently in a solution or test.

pub mod bench;
pub mod day;
pub mod grid;
pub mod input;
pub mod math;
pub mod project;
pub mod search;
pub mod visual;
