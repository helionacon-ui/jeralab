//! A small interpreter for matrix scripts in the familiar `.m` style: real matrices, ranges,
//! indexing, `if`/`for`/`while`, about 150 built-in functions and `plot`. Written from the
//! language's public documentation; no other implementation's source was used.

pub mod builtins;
pub mod builtins_compat;
pub mod builtins_ctrl;
pub mod builtins_design;
pub mod builtins_eng;
pub mod builtins_more;
pub mod builtins_robot;
pub mod builtins_stats;
pub mod builtins_x;
pub mod complex;
pub mod display;
pub mod interp;
pub mod lexer;
pub mod linalg;
pub mod parser;
pub mod value;

pub use interp::{Axes, Figure, Interp, LineStyle, Series};
pub use value::{Matrix, Value};
