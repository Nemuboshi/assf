//! Safe Windows-only wrapper around the GDI and DirectWrite font APIs; the
//! sole unsafe FFI boundary of ASSF.

#![cfg(windows)]
#![allow(
    unsafe_code,
    reason = "this crate is the single Windows-only FFI boundary for GDI and DirectWrite; the safe public API is in the same crate"
)]
#![allow(
    clippy::inline_always,
    reason = "the windows `#[implement]` macro expands to `#[inline(always)]` on its generated `from`, `as_interface_ref` and `as_impl_ptr`; those items are not written in this crate"
)]

/// GDI/DirectWrite probing for ASSF.
pub mod probe;
