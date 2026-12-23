//! Hardware-independent logic, so it can be tested on the computer.
#![cfg_attr(not(test), no_std)]

pub mod button;
pub mod color;
pub mod cycle;
