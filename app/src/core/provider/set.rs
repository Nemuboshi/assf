//! The backend switch over the indexed providers.

use crate::core::font::{FontProvider, LookupResult, ProviderError, SystemFontProvider};
use crate::core::model::{EmbeddedFont, StyleFontRequest};
use crate::core::provider::platform::{PlatformProvider, platform_label};

/// Which native backend analyses fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// The operating system's native font source.
    Platform,
    /// Classic VSFilter/GDI selection (Windows only).
    Gdi,
    /// The portable fontdb index.
    FontDb,
}

impl Backend {
    /// Label for the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Platform => platform_label(),
            Self::Gdi => "VSFilter（GDI）",
            Self::FontDb => "fontdb（通用）",
        }
    }

    /// The label of the backend picker: the libass path names its provider.
    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Platform => {
                #[cfg(target_os = "windows")]
                {
                    "libass（DirectWrite）"
                }
                #[cfg(target_os = "macos")]
                {
                    "libass（CoreText）"
                }
                #[cfg(target_os = "linux")]
                {
                    "libass（fontconfig）"
                }
                #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
                {
                    "libass"
                }
            }
            Self::Gdi => "VSFilter（GDI）",
            Self::FontDb => "fontdb（通用）",
        }
    }

    /// Whether this backend is compiled for the current target.
    #[must_use]
    pub const fn compiled(self) -> bool {
        match self {
            Self::Gdi => cfg!(target_os = "windows"),
            Self::Platform | Self::FontDb => true,
        }
    }
}

/// One engine's result for the inspector's “查找对比” panel (§5.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineOutcome {
    /// Engine label shown in the list.
    pub label: String,
    /// Whether the engine can run on this platform.
    pub available: bool,
    /// A short note when unavailable, or a description of the method.
    pub note: String,
    /// The engine's result for the current request, when available.
    pub result: Option<LookupResult>,
}

/// Both indexed providers and the active backend.
pub struct ProviderSet {
    platform: Option<PlatformProvider>,
    fontdb: SystemFontProvider,
    backend: Backend,
    gdi_available: bool,
    #[cfg(target_os = "windows")]
    gdi_cache: crate::core::provider::gdi_lookup::GdiCache,
}

impl std::fmt::Debug for ProviderSet {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProviderSet")
            .field("backend", &self.backend)
            .field("platform", &self.platform)
            .field("fontdb", &self.fontdb)
            .finish_non_exhaustive()
    }
}

impl ProviderSet {
    /// Loads the native source and the portable fallback.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when no provider can be indexed.
    pub fn load() -> Result<Self, ProviderError> {
        let platform = PlatformProvider::load().ok();
        let gdi_available = cfg!(target_os = "windows") && platform.is_some();
        let fontdb = SystemFontProvider::load()?;
        let backend = if platform.is_some() {
            Backend::Platform
        } else {
            Backend::FontDb
        };
        Ok(Self {
            platform,
            fontdb,
            backend,
            gdi_available,
            #[cfg(target_os = "windows")]
            gdi_cache: crate::core::provider::gdi_lookup::GdiCache::default(),
        })
    }

    /// Active backend.
    #[must_use]
    pub const fn backend(&self) -> Backend {
        self.backend
    }

    /// Whether DirectWrite/CoreText/fontconfig is available.
    #[must_use]
    pub const fn platform_available(&self) -> bool {
        self.platform.is_some()
    }

    /// Whether VSFilter/GDI is available on this build and machine.
    #[must_use]
    pub const fn gdi_available(&self) -> bool {
        self.gdi_available
    }

    /// Switches backend; returns false when the backend is unavailable.
    pub fn set_backend(&mut self, backend: Backend) -> bool {
        if backend == Backend::Platform && self.platform.is_none() {
            return false;
        }
        if backend == Backend::Gdi && !self.gdi_available {
            return false;
        }
        self.backend = backend;
        true
    }

    /// Face count of the active backend.
    #[must_use]
    pub fn face_count(&self) -> usize {
        match self.backend {
            Backend::Platform | Backend::Gdi => self
                .platform
                .as_ref()
                .map_or_else(|| self.fontdb.face_count(), PlatformProvider::face_count),
            Backend::FontDb => self.fontdb.face_count(),
        }
    }

    /// Resolves one style through the active backend.
    pub fn lookup(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult {
        match self.backend {
            Backend::Platform => self.platform.as_ref().map_or_else(
                || self.fontdb.lookup(request, embedded),
                |provider| provider.lookup_native(request, embedded),
            ),
            Backend::Gdi => {
                #[cfg(target_os = "windows")]
                {
                    self.platform.as_ref().map_or_else(
                        || self.fontdb.lookup(request, embedded),
                        |provider| {
                            crate::core::provider::gdi_lookup::lookup_gdi(
                                provider,
                                &self.gdi_cache,
                                request,
                                embedded,
                            )
                        },
                    )
                }
                #[cfg(not(target_os = "windows"))]
                {
                    self.fontdb.lookup(request, embedded)
                }
            }
            Backend::FontDb => self.fontdb.lookup(request, embedded),
        }
    }

    /// Rebuilds both indexes.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when the portable fallback disappears.
    pub fn rebuild(&mut self) -> Result<(), ProviderError> {
        let platform = PlatformProvider::load().ok();
        let fontdb = SystemFontProvider::load()?;
        self.gdi_available = cfg!(target_os = "windows") && platform.is_some();
        self.platform = platform;
        self.fontdb = fontdb;
        #[cfg(target_os = "windows")]
        {
            self.gdi_cache = crate::core::provider::gdi_lookup::GdiCache::default();
        }
        if !self.backend.compiled() {
            self.backend = Backend::FontDb;
        }
        if self.backend == Backend::Platform && self.platform.is_none() {
            self.backend = Backend::FontDb;
        }
        if self.backend == Backend::Gdi && !self.gdi_available {
            self.backend = Backend::FontDb;
        }
        Ok(())
    }

    /// Every engine's result; unavailable engines are named with a reason, not dropped.
    #[must_use]
    pub fn compare(
        &self,
        request: &StyleFontRequest,
        embedded: &[EmbeddedFont],
    ) -> Vec<EngineOutcome> {
        let mut engines = Vec::new();
        match &self.platform {
            Some(platform) => engines.push(EngineOutcome {
                label: format!("libass（{}）", platform_label()),
                available: true,
                note: "名称 + 样式打分 + 逐字回退".to_owned(),
                result: Some(platform.lookup_native(request, embedded)),
            }),
            None => engines.push(EngineOutcome {
                label: format!("libass（{}）", platform_label()),
                available: false,
                note: "本机无此平台字体源".to_owned(),
                result: None,
            }),
        }
        #[cfg(target_os = "windows")]
        {
            let result = self.platform.as_ref().map(|platform| {
                crate::core::provider::gdi_lookup::lookup_gdi(
                    platform,
                    &self.gdi_cache,
                    request,
                    embedded,
                )
            });
            engines.push(EngineOutcome {
                label: "VSFilter（GDI）".to_owned(),
                available: result.is_some(),
                note: "CreateFontIndirect + GetTextFace，文件名为反查".to_owned(),
                result,
            });
        }
        #[cfg(not(target_os = "windows"))]
        {
            engines.push(EngineOutcome {
                label: "VSFilter（GDI）".to_owned(),
                available: false,
                note: "仅 Windows".to_owned(),
                result: None,
            });
        }
        engines.push(EngineOutcome {
            label: "fontdb（通用）".to_owned(),
            available: true,
            note: "可移植字体索引".to_owned(),
            result: Some(self.fontdb.lookup(request, embedded)),
        });
        let unavailable: [(&str, &str); 2] = if cfg!(target_os = "windows") {
            [("CoreText", "仅 macOS"), ("fontconfig", "仅 Linux")]
        } else if cfg!(target_os = "macos") {
            [("DirectWrite", "仅 Windows"), ("fontconfig", "仅 Linux")]
        } else {
            [("DirectWrite", "仅 Windows"), ("CoreText", "仅 macOS")]
        };
        for (label, note) in unavailable {
            engines.push(EngineOutcome {
                label: label.to_owned(),
                available: false,
                note: note.to_owned(),
                result: None,
            });
        }
        engines
    }
}

impl FontProvider for ProviderSet {
    fn name(&self) -> &'static str {
        self.backend.label()
    }

    fn lookup(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult {
        Self::lookup(self, request, embedded)
    }
}
