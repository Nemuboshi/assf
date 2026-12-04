//! Safe Windows-only wrapper around the GDI and DirectWrite font APIs used by
//! ASSF.
//!
//! The main crate keeps `unsafe_code = "forbid"`; all FFI and COM calls live
//! here. The public surface is small and safe: select the face GDI would use,
//! ask GDI which glyphs a face contains, and ask DirectWrite's system fallback
//! which family covers a code point.

#![cfg(windows)]
#![allow(
    unsafe_code,
    reason = "this crate is the single Windows-only FFI boundary for GDI and DirectWrite; the safe public API is in the same crate"
)]
// `#[implement]` generates `#[inline(always)]` on `from`, `as_interface_ref`
// and `as_impl_ptr`; those items are macro output, not code written here.
#![allow(
    clippy::inline_always,
    reason = "the windows `#[implement]` macro expands to `#[inline(always)]` on its generated `from`, `as_interface_ref` and `as_impl_ptr`; those items are not written in this crate"
)]

/// GDI/DirectWrite probing for ASSF.
pub mod probe;
