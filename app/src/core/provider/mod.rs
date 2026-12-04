//! The font providers and the backend switch over them.
//!
//! `platform` is the native source through font-kit (DirectWrite, CoreText,
//! fontconfig) with `fontdb` as the portable fallback; `set` owns the switch;
//! `name_probe` and `gdi_lookup` are the Windows-only seams.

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
