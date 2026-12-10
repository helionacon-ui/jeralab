//! OctaveCraft's engine, with no user interface: block diagrams ([`diagram`]), their simulation
//! ([`sim`]), linear systems ([`lti`]) and the matrix-script language ([`mlang`]).

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented))]

pub mod control;
pub mod diagram;
pub mod lti;
pub mod mlang;
pub mod sim;
pub mod sym;
