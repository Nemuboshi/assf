//! Re-exports for the native providers.
//!
//! The implementation lives in [`crate::core::provider`]; this path is kept so
//! existing callers of `core::platform` keep working.

pub use crate::core::provider::{
    Backend, EngineOutcome, PlatformProvider, ProviderSet, platform::platform_label,
};
