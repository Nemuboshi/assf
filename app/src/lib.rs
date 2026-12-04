//! ASSF: subtitle font inspection on Native Shell.
#![allow(
    clippy::multiple_crate_versions,
    reason = "nsh 0.8.1's platform and rendering dependency graph pins incompatible major versions of Windows, TOML and crypto crates; this app cannot unify transitive dependencies it does not control"
)]

/// Pure-Rust subtitle parsing, font matching and packing.
pub mod core;
/// Native nsh application views.
pub mod ui;

pub use ui::App;

use nsh_core::prelude::*;

/// The app's UI set (`nsh.json` `"rust"`): what a TSX entry may import.
#[native_module("assf/native")]
fn native(registry: &mut Registry) {
    let _ = registry.register::<App>();
}
