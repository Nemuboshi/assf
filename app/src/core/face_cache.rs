//! Font file bytes and parsed name tables, read once and reused.
//! Reading/parsing per question dominates lookup; answers come from memory.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};

use font_kit::handle::Handle as KitHandle;

use crate::core::charset::CharSet;
use crate::core::face::{FontFace, FontSource};

/// The metadata read from a parsed face, without loading a rasterizer.
#[derive(Debug, Clone)]
pub struct ParsedMeta {
    /// Family name from the name table, or the file stem when absent.
    pub family: String,
    /// Full name from the name table, or the family when absent.
    pub full_name: String,
    /// PostScript name, preferring the Macintosh record.
    pub postscript_name: String,
    /// Weight in the usual 100–900 scale.
    pub weight: u16,
    /// Whether the face is italic or oblique.
    pub italic: bool,
}

/// One face's metadata, path and collection index.
pub type FaceMeta = (ParsedMeta, Option<PathBuf>, u32);

impl ParsedMeta {
    /// Reads the name table and style of an already parsed face.
    #[must_use]
    pub fn from_ttf(parsed: &ttf_parser::Face<'_>, fallback_family: &str) -> Self {
        let mut family = String::new();
        let mut full_name = String::new();
        let mut postscript_name = String::new();
        let mut mac_postscript = String::new();
        for name in parsed.names() {
            if name.name_id == ttf_parser::name_id::POST_SCRIPT_NAME {
                let Some(value) = postscript_record_text(&name) else {
                    continue;
                };
                if name.platform_id == ttf_parser::PlatformId::Macintosh
                    && mac_postscript.is_empty()
                {
                    mac_postscript = value;
                } else if postscript_name.is_empty() {
                    postscript_name = value;
                }
                continue;
            }
            let Some(value) = name.to_string() else {
                continue;
            };
            if value.is_empty() {
                continue;
            }
            if !name.is_unicode() {
                continue;
            }
            if matches!(
                name.name_id,
                ttf_parser::name_id::FAMILY | ttf_parser::name_id::TYPOGRAPHIC_FAMILY
            ) && family.is_empty()
            {
                family = value;
            } else if name.name_id == ttf_parser::name_id::FULL_NAME && full_name.is_empty() {
                full_name = value;
            }
        }
        if !mac_postscript.is_empty() {
            postscript_name = mac_postscript;
        }
        let family = if family.is_empty() {
            fallback_family.to_owned()
        } else {
            family
        };
        if full_name.is_empty() {
            full_name.clone_from(&family);
        }
        Self {
            family,
            full_name,
            postscript_name,
            weight: parsed.weight().to_number(),
            italic: parsed.is_italic() || parsed.is_oblique(),
        }
    }

    /// Builds the face record this metadata describes.
    #[must_use]
    pub fn face(&self, path: Option<PathBuf>, face_index: u32) -> FontFace {
        let subfamily = if self.italic && self.weight >= 600 {
            "Bold Italic"
        } else if self.weight >= 600 {
            "Bold"
        } else if self.italic {
            "Italic"
        } else {
            "Regular"
        };
        FontFace {
            family: self.family.clone(),
            subfamily: subfamily.to_owned(),
            full_name: self.full_name.clone(),
            postscript_name: self.postscript_name.clone(),
            path,
            face_index,
            weight: self.weight,
            italic: self.italic,
            source: FontSource::System,
        }
    }
}

type CharSetMap = HashMap<PathBuf, HashMap<u32, Option<Rc<CharSet>>>>;

/// Font file bytes and name tables, read once and reused.
pub struct FaceCache {
    files: RefCell<HashMap<PathBuf, Rc<Vec<u8>>>>,
    metas: RefCell<HashMap<PathBuf, HashMap<u32, Rc<FaceMeta>>>>,
    charsets: RefCell<CharSetMap>,
}

impl std::fmt::Debug for FaceCache {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FaceCache")
            .field("files", &self.files.borrow().len())
            .field("metas", &self.metas.borrow().len())
            .field("charsets", &self.charsets.borrow().len())
            .finish_non_exhaustive()
    }
}

impl FaceCache {
    /// An empty cache; nothing is read until asked.
    #[must_use]
    pub fn new() -> Self {
        Self {
            files: RefCell::new(HashMap::new()),
            metas: RefCell::new(HashMap::new()),
            charsets: RefCell::new(HashMap::new()),
        }
    }

    /// The file's bytes, read on first ask.
    fn file_bytes(&self, path: &Path) -> Option<Rc<Vec<u8>>> {
        if let Some(bytes) = self.files.borrow().get(path) {
            return Some(Rc::clone(bytes));
        }
        let bytes = Rc::new(std::fs::read(path).ok()?);
        let _ = self
            .files
            .borrow_mut()
            .insert(path.to_path_buf(), Rc::clone(&bytes));
        Some(bytes)
    }

    /// Runs `action` on a parsed face. `None` for handles with no file, which
    /// the caller answers through font-kit instead.
    pub fn with_parsed<T>(
        &self,
        handle: &KitHandle,
        action: impl FnOnce(&ttf_parser::Face<'_>, &Path, u32) -> T,
    ) -> Option<T> {
        match handle {
            KitHandle::Path { path, font_index } => {
                let bytes = self.file_bytes(path)?;
                let parsed = ttf_parser::Face::parse(&bytes, *font_index).ok()?;
                Some(action(&parsed, path, *font_index))
            }
            KitHandle::Memory { .. } => None,
        }
    }

    /// The cached metadata for a file-backed handle.
    pub fn meta(&self, handle: &KitHandle) -> Option<Rc<FaceMeta>> {
        let KitHandle::Path { path, font_index } = handle else {
            return None;
        };
        if let Some(cached) = self
            .metas
            .borrow()
            .get(path)
            .and_then(|faces| faces.get(font_index))
        {
            return Some(Rc::clone(cached));
        }
        let meta = Rc::new(self.with_parsed(handle, |parsed, path, index| {
            (
                ParsedMeta::from_ttf(parsed, &fallback_family_name(path)),
                Some(path.to_path_buf()),
                index,
            )
        })?);
        let _ = self
            .metas
            .borrow_mut()
            .entry(path.clone())
            .or_default()
            .insert(*font_index, Rc::clone(&meta));
        Some(meta)
    }

    /// The face's exact coverage; a parse failure is cached as absent.
    pub fn charset(&self, handle: &KitHandle) -> Option<Rc<CharSet>> {
        let KitHandle::Path { path, font_index } = handle else {
            return None;
        };
        self.charset_at(path, *font_index)
    }

    /// Whether a file-backed face contains `character`.
    #[must_use]
    pub fn contains(&self, handle: &KitHandle, character: char) -> bool {
        self.charset(handle)
            .is_some_and(|charset| charset.contains(character))
    }

    /// Whether the face at `path`/`face_index` contains `character`.
    #[must_use]
    pub fn contains_path(&self, path: &Path, face_index: u32, character: char) -> bool {
        self.charset_at(path, face_index)
            .is_some_and(|charset| charset.contains(character))
    }

    fn charset_at(&self, path: &Path, face_index: u32) -> Option<Rc<CharSet>> {
        if let Some(cached) = self
            .charsets
            .borrow()
            .get(path)
            .and_then(|faces| faces.get(&face_index))
        {
            return cached.clone();
        }
        let bytes = self.file_bytes(path);
        let charset = bytes.and_then(|bytes| {
            let parsed = ttf_parser::Face::parse(&bytes, face_index).ok()?;
            Some(Rc::new(CharSet::from_face(&parsed)))
        });
        let _ = self
            .charsets
            .borrow_mut()
            .entry(path.to_path_buf())
            .or_default()
            .insert(face_index, charset.clone());
        charset
    }
}

impl Default for FaceCache {
    fn default() -> Self {
        Self::new()
    }
}

fn postscript_record_text(name: &ttf_parser::name::Name<'_>) -> Option<String> {
    name.to_string().or_else(|| {
        (name.platform_id == ttf_parser::PlatformId::Macintosh).then(|| {
            name.name
                .iter()
                .map(|byte| char::from(*byte))
                .collect::<String>()
        })
    })
}

fn fallback_family_name(path: &Path) -> String {
    path.file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("unknown")
        .to_owned()
}
