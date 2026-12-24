//! What the light does, without the chip or Matter, so it can be tested on the
//! computer.
#![cfg_attr(not(test), no_std)]

pub mod color;
pub mod diag;
pub mod gesture;
pub mod overlay;
