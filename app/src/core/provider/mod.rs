//! The font providers and the backend switch over them.

/// The Windows-only VSFilter/GDI selection path.
#[cfg(target_os = "windows")]
pub mod gdi_lookup;
/// DirectWrite name-table probing behind a portable seam.
pub mod name_probe;
/// Native platform font providers.
pub mod platform;
/// The backend switch over the indexed providers.
pub mod set;

pub use self::platform::{Backend, EngineOutcome, PlatformProvider, ProviderSet};
