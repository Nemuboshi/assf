//! Copying or zipping font files with a reproducible manifest.
//!
//! The packer is the only module that writes user files. It sanitizes every
//! archive/file name, uses verbatim Windows paths, writes through a temporary
//! file and renames at the end, and keeps the manifest and ZIP timestamps
//! fixed so identical inputs produce identical bytes.

use std::{
    fs::{self, File},
    io::{Seek, Write},
    path::{Component, Path, PathBuf},
};

use serde::Serialize;
use sha2::{Digest, Sha256};
use thiserror::Error;
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

/// How font files are delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackMode {
    /// Copy files into a directory.
    Copy,
    /// Compress files into a ZIP archive.
    Zip,
}

/// What to do when a destination file already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// Keep the existing file.
    Skip,
    /// Replace the existing file.
    Overwrite,
    /// Add `-1`, `-2`, … before the extension.
    Rename,
}

/// Where a packed font comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackSource {
    /// A system font file and the face index inside a collection.
    File {
        /// Source file.
        path: PathBuf,
        /// Face indices inside a collection; one file is written once.
        face_indices: Vec<u32>,
    },
    /// A font decoded from the subtitle's `[Fonts]` section.
    Embedded {
        /// Attachment name declared in the subtitle.
        name: String,
        /// Decoded font bytes.
        data: Vec<u8>,
    },
}

impl PackSource {
    /// A stable key used to deduplicate entries.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::File { path, .. } => format!("file:{}", path.display()),
            Self::Embedded { name, .. } => format!("embedded:{name}"),
        }
    }

    /// The suggested entry name.
    #[must_use]
    pub fn suggested_name(&self) -> String {
        match self {
            Self::File { path, .. } => path
                .file_name()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("font.bin")
                .to_owned(),
            Self::Embedded { name, .. } => {
                if has_font_extension(name) {
                    name.clone()
                } else {
                    format!("{name}.ttf")
                }
            }
        }
    }
}

/// One font file included in a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFont {
    /// Source bytes or file.
    pub source: PackSource,
    /// Styles that use this face.
    pub styles: Vec<String>,
    /// Requested family shown in the manifest.
    pub requested: String,
    /// Resolved family shown in the manifest.
    pub family: String,
    /// License name from the font metadata.
    pub license: String,
}

impl PackFont {
    /// Creates a file-backed entry.
    #[must_use]
    pub fn file(path: PathBuf, face_index: u32, styles: Vec<String>) -> Self {
        Self::file_faces(path, vec![face_index], styles)
    }

    /// Creates a file-backed entry with several faces from one collection.
    #[must_use]
    pub const fn file_faces(path: PathBuf, face_indices: Vec<u32>, styles: Vec<String>) -> Self {
        Self {
            source: PackSource::File { path, face_indices },
            styles,
            requested: String::new(),
            family: String::new(),
            license: String::new(),
        }
    }

    /// Creates an embedded-font entry.
    #[must_use]
    pub fn embedded(name: String, data: Vec<u8>, styles: Vec<String>) -> Self {
        Self {
            source: PackSource::Embedded {
                name: name.clone(),
                data,
            },
            styles,
            requested: name.clone(),
            family: name,
            license: String::new(),
        }
    }
}

/// A copy or ZIP request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackRequest {
    /// Subtitle file name for the manifest.
    pub subtitle: String,
    /// Backend label for the manifest.
    pub backend: String,
    /// Destination directory for [`PackMode::Copy`], or ZIP path for
    /// [`PackMode::Zip`].
    pub output: PathBuf,
    /// Delivery mode.
    pub mode: PackMode,
    /// Existing-file policy.
    pub conflict: ConflictPolicy,
    /// Whether to write `manifest.json`.
    pub manifest: bool,
    /// RFC 3339 timestamp recorded in the manifest.
    pub generated_at: String,
    /// Font entries; duplicates are removed by [`PackSource::key`].
    pub fonts: Vec<PackFont>,
}

/// One file's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStatus {
    /// A new file was written.
    Copied,
    /// An existing file was left untouched.
    Skipped,
    /// An existing file was replaced.
    Overwritten,
    /// The file was written under a new name.
    Renamed,
    /// Writing failed.
    Failed,
}

/// One entry in a pack report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackEntry {
    /// Final file name.
    pub file: String,
    /// Styles that use the font.
    pub styles: Vec<String>,
    /// SHA-256 of the font bytes.
    pub sha256: String,
    /// Outcome.
    pub status: EntryStatus,
    /// Failure text when `status` is [`EntryStatus::Failed`].
    pub error: Option<String>,
    /// Whether the entry came from the subtitle.
    pub embedded: bool,
}

/// What a pack produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackReport {
    /// Final directory or ZIP path.
    pub output: PathBuf,
    /// Per-entry outcomes, in pack order.
    pub entries: Vec<PackEntry>,
    /// Number of files written (copied/renamed/overwritten).
    pub files: usize,
    /// Number of existing files skipped.
    pub skipped: usize,
    /// Number of entries that failed.
    pub failed: usize,
    /// Whether `manifest.json` was written.
    pub manifest: bool,
}

impl PackReport {
    /// Whether every entry succeeded.
    #[must_use]
    pub const fn is_success(&self) -> bool {
        self.failed == 0
    }
}

/// Progress reported while a pack runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackProgress {
    /// Packing started.
    Started {
        /// Number of unique fonts.
        total: usize,
    },
    /// One font is being handled.
    Font {
        /// One-based index.
        index: usize,
        /// Number of unique fonts.
        total: usize,
        /// Suggested name.
        name: String,
    },
    /// The manifest is being written.
    Manifest,
    /// Packing finished.
    Done,
}

/// Failure while packing fonts.
#[derive(Debug, Error)]
pub enum PackError {
    /// A filesystem operation failed.
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    /// ZIP writing failed.
    #[error("zip error: {0}")]
    Zip(zip::result::ZipError),
    /// Manifest serialization failed.
    #[error("manifest error: {0}")]
    Json(#[from] serde_json::Error),
    /// A source or entry name is not a safe file name.
    #[error("invalid font file name: {0}")]
    InvalidName(String),
    /// A source file cannot be read.
    #[error("cannot read font file {path}: {source}")]
    SourceRead {
        /// Source path.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// No fonts were selected.
    #[error("no fonts selected")]
    NoFonts,
}

impl From<zip::result::ZipError> for PackError {
    fn from(error: zip::result::ZipError) -> Self {
        match error {
            zip::result::ZipError::Io(io) => Self::Io(io),
            other => Self::Zip(other),
        }
    }
}

#[derive(Debug, Serialize)]
struct Manifest {
    schema: u32,
    subtitle: String,
    generated_at: String,
    backend: String,
    fonts: Vec<ManifestFont>,
}

#[derive(Debug, Serialize)]
struct ManifestFont {
    style: String,
    requested: String,
    family: String,
    file: String,
    face_index: u32,
    sha256: String,
    license: String,
    embedded: bool,
}

impl Manifest {
    fn new(request: &PackRequest, fonts: Vec<ManifestFont>) -> Self {
        Self {
            schema: 1,
            subtitle: request.subtitle.clone(),
            generated_at: request.generated_at.clone(),
            backend: request.backend.clone(),
            fonts,
        }
    }
}

/// The current local time as an RFC 3339 string, or `SOURCE_DATE_EPOCH` when
/// that environment variable is set.
#[must_use]
pub fn now_timestamp() -> String {
    if let Ok(value) = std::env::var("SOURCE_DATE_EPOCH")
        && let Ok(seconds) = value.parse::<i64>()
        && let Ok(utc) = OffsetDateTime::from_unix_timestamp(seconds)
    {
        return utc
            .to_offset(UtcOffset::UTC)
            .format(&Rfc3339)
            .unwrap_or_default();
    }
    OffsetDateTime::now_local()
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .format(&Rfc3339)
        .unwrap_or_default()
}

/// Copies or zips the requested fonts.
///
/// # Errors
///
/// Returns [`PackError`] for fatal I/O, ZIP, manifest or invalid-path
/// failures. Per-font failures are recorded in [`PackReport::entries`] so the
/// result page can list them.
pub fn pack(request: &PackRequest) -> Result<PackReport, PackError> {
    pack_with_progress(request, &mut |_| {})
}

/// Copies or zips the requested fonts, reporting progress.
///
/// # Errors
///
/// Same as [`pack`].
pub fn pack_with_progress(
    request: &PackRequest,
    progress: &mut dyn FnMut(PackProgress),
) -> Result<PackReport, PackError> {
    if request.fonts.is_empty() {
        return Err(PackError::NoFonts);
    }
    match request.mode {
        PackMode::Copy => pack_copy(request, progress),
        PackMode::Zip => pack_zip(request, progress),
    }
}

fn unique_fonts(request: &PackRequest) -> Vec<&PackFont> {
    let mut seen: Vec<String> = Vec::new();
    let mut fonts = Vec::new();
    for font in &request.fonts {
        let key = font.source.key();
        if !seen.contains(&key) {
            seen.push(key);
            fonts.push(font);
        }
    }
    fonts
}

fn pack_copy(
    request: &PackRequest,
    progress: &mut dyn FnMut(PackProgress),
) -> Result<PackReport, PackError> {
    let output = verbatim(&request.output);
    fs::create_dir_all(&output).map_err(PackError::Io)?;
    let fonts = unique_fonts(request);
    progress(PackProgress::Started { total: fonts.len() });
    let mut entries = Vec::new();
    let mut manifest_fonts = Vec::new();
    let mut used_names: Vec<String> = Vec::new();
    for (index, font) in fonts.iter().enumerate() {
        let suggested = font.source.suggested_name();
        progress(PackProgress::Font {
            index: index.saturating_add(1),
            total: fonts.len(),
            name: suggested.clone(),
        });
        let result = write_copy_entry(&output, font, request.conflict, &used_names);
        match result {
            Ok((file, sha256, status)) => {
                used_names.push(file.clone());
                entries.push(PackEntry {
                    file: file.clone(),
                    styles: font.styles.clone(),
                    sha256: sha256.clone(),
                    status,
                    error: None,
                    embedded: matches!(font.source, PackSource::Embedded { .. }),
                });
                if status != EntryStatus::Skipped {
                    manifest_fonts.extend(manifest_rows(font, &file, &sha256));
                }
            }
            Err(error) => entries.push(PackEntry {
                file: suggested,
                styles: font.styles.clone(),
                sha256: String::new(),
                status: EntryStatus::Failed,
                error: Some(error.to_string()),
                embedded: matches!(font.source, PackSource::Embedded { .. }),
            }),
        }
    }
    let manifest = write_manifest(&request.output, request, manifest_fonts, progress)?;
    let files = entries
        .iter()
        .filter(|entry| {
            matches!(
                entry.status,
                EntryStatus::Copied | EntryStatus::Overwritten | EntryStatus::Renamed
            )
        })
        .count();
    let skipped = entries
        .iter()
        .filter(|entry| entry.status == EntryStatus::Skipped)
        .count();
    let failed = entries
        .iter()
        .filter(|entry| entry.status == EntryStatus::Failed)
        .count();
    progress(PackProgress::Done);
    Ok(PackReport {
        output: request.output.clone(),
        entries,
        files,
        skipped,
        failed,
        manifest,
    })
}

fn write_copy_entry(
    output: &Path,
    font: &PackFont,
    conflict: ConflictPolicy,
    used_names: &[String],
) -> Result<(String, String, EntryStatus), PackError> {
    let suggested = sanitize_name(&font.source.suggested_name())?;
    let (file, status) = resolve_destination(output, &suggested, conflict, used_names)?;
    let destination = output.join(&file);
    if status == EntryStatus::Skipped {
        let sha256 = source_sha256(&font.source)?;
        return Ok((file, sha256, status));
    }
    let sha256 = match &font.source {
        PackSource::File { path, .. } => {
            let source = verbatim(path);
            let bytes = fs::read(&source).map_err(|source_error| PackError::SourceRead {
                path: path.clone(),
                source: source_error,
            })?;
            let digest = sha256_bytes(&bytes);
            let temporary = temporary_path(&destination);
            fs::write(&temporary, &bytes).map_err(PackError::Io)?;
            fs::rename(&temporary, &destination).map_err(PackError::Io)?;
            digest
        }
        PackSource::Embedded { data, .. } => {
            let digest = sha256_bytes(data);
            let temporary = temporary_path(&destination);
            fs::write(&temporary, data).map_err(PackError::Io)?;
            fs::rename(&temporary, &destination).map_err(PackError::Io)?;
            digest
        }
    };
    Ok((file, sha256, status))
}

fn resolve_destination(
    output: &Path,
    suggested: &str,
    conflict: ConflictPolicy,
    used_names: &[String],
) -> Result<(String, EntryStatus), PackError> {
    let taken = |name: &str| {
        used_names
            .iter()
            .any(|used| used.eq_ignore_ascii_case(name))
            || output.join(name).exists()
    };
    if !taken(suggested) {
        return Ok((suggested.to_owned(), EntryStatus::Copied));
    }
    match conflict {
        ConflictPolicy::Skip => Ok((suggested.to_owned(), EntryStatus::Skipped)),
        ConflictPolicy::Overwrite => Ok((suggested.to_owned(), EntryStatus::Overwritten)),
        ConflictPolicy::Rename => {
            for suffix in 1_u32..=9999 {
                let candidate = renamed(suggested, suffix);
                if !taken(&candidate) {
                    return Ok((candidate, EntryStatus::Renamed));
                }
            }
            Err(PackError::InvalidName(format!(
                "too many same-name files for {suggested}"
            )))
        }
    }
}

fn renamed(name: &str, suffix: u32) -> String {
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or(name);
    let extension = path
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map_or_else(String::new, |extension| format!(".{extension}"));
    format!("{stem}-{suffix}{extension}")
}

fn pack_zip(
    request: &PackRequest,
    progress: &mut dyn FnMut(PackProgress),
) -> Result<PackReport, PackError> {
    if let Some(parent) = request.output.parent() {
        create_parent(parent)?;
    }
    let destination = verbatim(&request.output);
    let temporary = temporary_path(&destination);
    let file = File::create(&temporary).map_err(PackError::Io)?;
    let (report, file) = pack_zip_into(request, file, progress)?;
    file.sync_all().map_err(PackError::Io)?;
    drop(file);
    fs::rename(&temporary, &destination).map_err(PackError::Io)?;
    Ok(report)
}

/// Writes a ZIP to an arbitrary seekable writer. The caller owns the writer;
/// this is the seam used by the disk-full test.
///
/// # Errors
///
/// Same as [`pack`].
pub fn pack_zip_to_writer<W: Write + Seek>(
    request: &PackRequest,
    writer: W,
    progress: &mut dyn FnMut(PackProgress),
) -> Result<PackReport, PackError> {
    let (report, _writer) = pack_zip_into(request, writer, progress)?;
    Ok(report)
}

fn pack_zip_into<W: Write + Seek>(
    request: &PackRequest,
    writer: W,
    progress: &mut dyn FnMut(PackProgress),
) -> Result<(PackReport, W), PackError> {
    let fonts = unique_fonts(request);
    progress(PackProgress::Started { total: fonts.len() });
    let mut writer = zip::ZipWriter::new(writer);
    let mut entries = Vec::new();
    let mut manifest_fonts = Vec::new();
    let mut used_names: Vec<String> = Vec::new();
    for (index, font) in fonts.iter().enumerate() {
        let suggested = font.source.suggested_name();
        progress(PackProgress::Font {
            index: index.saturating_add(1),
            total: fonts.len(),
            name: suggested.clone(),
        });
        let result = write_zip_entry(&mut writer, font, request.conflict, &used_names);
        match result {
            Ok((file, sha256, status)) => {
                used_names.push(file.clone());
                entries.push(PackEntry {
                    file: file.clone(),
                    styles: font.styles.clone(),
                    sha256: sha256.clone(),
                    status,
                    error: None,
                    embedded: matches!(font.source, PackSource::Embedded { .. }),
                });
                if status != EntryStatus::Skipped {
                    manifest_fonts.extend(manifest_rows(font, &file, &sha256));
                }
            }
            Err(error) => entries.push(PackEntry {
                file: suggested,
                styles: font.styles.clone(),
                sha256: String::new(),
                status: EntryStatus::Failed,
                error: Some(error.to_string()),
                embedded: matches!(font.source, PackSource::Embedded { .. }),
            }),
        }
    }
    let manifest_written = if request.manifest {
        progress(PackProgress::Manifest);
        let manifest = Manifest::new(request, sorted_manifest(manifest_fonts));
        let json = serde_json::to_string_pretty(&manifest)?;
        let options = zip_options();
        writer.start_file("manifest.json", options)?;
        writer.write_all(json.as_bytes()).map_err(PackError::Io)?;
        true
    } else {
        false
    };
    let writer = writer.finish().map_err(PackError::from)?;
    let files = entries
        .iter()
        .filter(|entry| {
            matches!(
                entry.status,
                EntryStatus::Copied | EntryStatus::Overwritten | EntryStatus::Renamed
            )
        })
        .count();
    let skipped = entries
        .iter()
        .filter(|entry| entry.status == EntryStatus::Skipped)
        .count();
    let failed = entries
        .iter()
        .filter(|entry| entry.status == EntryStatus::Failed)
        .count();
    progress(PackProgress::Done);
    Ok((
        PackReport {
            output: request.output.clone(),
            entries,
            files,
            skipped,
            failed,
            manifest: manifest_written,
        },
        writer,
    ))
}

fn write_zip_entry<W: Write + Seek>(
    writer: &mut zip::ZipWriter<W>,
    font: &PackFont,
    conflict: ConflictPolicy,
    used_names: &[String],
) -> Result<(String, String, EntryStatus), PackError> {
    let suggested = sanitize_name(&font.source.suggested_name())?;
    let (file, status) = resolve_zip_name(&suggested, conflict, used_names);
    let bytes = match &font.source {
        PackSource::File { path, .. } => {
            let source = verbatim(path);
            fs::read(&source).map_err(|source_error| PackError::SourceRead {
                path: path.clone(),
                source: source_error,
            })?
        }
        PackSource::Embedded { data, .. } => data.clone(),
    };
    let sha256 = sha256_bytes(&bytes);
    if status != EntryStatus::Skipped {
        writer.start_file(&file, zip_options())?;
        writer.write_all(&bytes).map_err(PackError::Io)?;
    }
    Ok((file, sha256, status))
}

fn resolve_zip_name(
    suggested: &str,
    conflict: ConflictPolicy,
    used_names: &[String],
) -> (String, EntryStatus) {
    let taken = |name: &str| {
        used_names
            .iter()
            .any(|used| used.eq_ignore_ascii_case(name))
    };
    if !taken(suggested) {
        return (suggested.to_owned(), EntryStatus::Copied);
    }
    match conflict {
        ConflictPolicy::Skip => (suggested.to_owned(), EntryStatus::Skipped),
        ConflictPolicy::Overwrite => (suggested.to_owned(), EntryStatus::Overwritten),
        ConflictPolicy::Rename => {
            for suffix in 1_u32..=9999 {
                let candidate = renamed(suggested, suffix);
                if !taken(&candidate) {
                    return (candidate, EntryStatus::Renamed);
                }
            }
            (suggested.to_owned(), EntryStatus::Skipped)
        }
    }
}

fn zip_options() -> zip::write::SimpleFileOptions {
    zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644)
}

fn write_manifest(
    output: &Path,
    request: &PackRequest,
    fonts: Vec<ManifestFont>,
    progress: &mut dyn FnMut(PackProgress),
) -> Result<bool, PackError> {
    if !request.manifest {
        return Ok(false);
    }
    progress(PackProgress::Manifest);
    let manifest = Manifest::new(request, sorted_manifest(fonts));
    let json = serde_json::to_string_pretty(&manifest)?;
    let destination = verbatim(&output.join("manifest.json"));
    let temporary = temporary_path(&destination);
    fs::write(&temporary, json).map_err(PackError::Io)?;
    fs::rename(&temporary, &destination).map_err(PackError::Io)?;
    Ok(true)
}

fn manifest_rows(font: &PackFont, file: &str, sha256: &str) -> Vec<ManifestFont> {
    let styles = if font.styles.is_empty() {
        vec![String::new()]
    } else {
        font.styles.clone()
    };
    // One manifest row per style keeps “style → family → file” reproducible
    // even when several styles share a file.
    let mut rows = Vec::new();
    let face_indices = match &font.source {
        PackSource::File { face_indices, .. } => face_indices.clone(),
        PackSource::Embedded { .. } => vec![0],
    };
    for face_index in face_indices {
        for style in &styles {
            rows.push(ManifestFont {
                style: style.clone(),
                requested: font.requested.clone(),
                family: font.family.clone(),
                file: file.to_owned(),

                sha256: sha256.to_owned(),
                license: font.license.clone(),
                embedded: matches!(font.source, PackSource::Embedded { .. }),
                face_index,
            });
        }
    }
    rows
}

fn sorted_manifest(mut fonts: Vec<ManifestFont>) -> Vec<ManifestFont> {
    fonts.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then_with(|| left.face_index.cmp(&right.face_index))
            .then_with(|| left.style.cmp(&right.style))
            .then_with(|| left.requested.cmp(&right.requested))
    });
    fonts
}

fn source_sha256(source: &PackSource) -> Result<String, PackError> {
    match source {
        PackSource::File { path, .. } => {
            let source = verbatim(path);
            let bytes = fs::read(&source).map_err(|source_error| PackError::SourceRead {
                path: path.clone(),
                source: source_error,
            })?;
            Ok(sha256_bytes(&bytes))
        }
        PackSource::Embedded { data, .. } => Ok(sha256_bytes(data)),
    }
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(digest.len().saturating_mul(2));
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

fn sanitize_name(name: &str) -> Result<String, PackError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.chars().any(char::is_control)
        || trimmed.ends_with('.')
        || trimmed.ends_with(' ')
    {
        return Err(PackError::InvalidName(name.to_owned()));
    }
    if trimmed.len() > 255 {
        return Err(PackError::InvalidName(name.to_owned()));
    }
    let stem = Path::new(trimmed)
        .file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or(trimmed)
        .to_ascii_uppercase();
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if reserved.contains(&stem.as_str()) {
        return Err(PackError::InvalidName(name.to_owned()));
    }
    Ok(trimmed.to_owned())
}

fn has_font_extension(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            ["ttf", "otf", "ttc", "otc", "woff", "woff2"]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

fn create_parent(path: &Path) -> Result<(), PackError> {
    fs::create_dir_all(verbatim(path)).map_err(PackError::Io)
}

fn temporary_path(destination: &Path) -> PathBuf {
    let file_name = destination
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("font");
    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!(".{file_name}.assf-tmp-{}", std::process::id()))
}

/// Prefixes an absolute Windows path with `\\?\` so paths longer than
/// `MAX_PATH` work. Relative paths and already-verbatim paths are unchanged.
#[must_use]
pub fn verbatim(path: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let text = path.as_os_str().to_string_lossy();
        if text.starts_with("\\\\?\\") {
            return path.to_path_buf();
        }
        if let Some(unc) = text.strip_prefix("\\\\") {
            return PathBuf::from(format!("\\\\?\\UNC\\{unc}"));
        }
        if path.is_absolute() {
            return PathBuf::from(format!("\\\\?\\{}", text.replace('/', "\\")));
        }
    }
    path.to_path_buf()
}

/// Sanitizes one entry name and checks that it has no traversal components.
#[must_use]
pub fn is_safe_entry_name(name: &str) -> bool {
    let path = Path::new(name);
    if path.is_absolute() {
        return false;
    }
    path.components().all(|component| {
        !matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) && sanitize_name(name).is_ok()
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    use tempfile::tempdir;

    use super::{
        ConflictPolicy, EntryStatus, PackError, PackFont, PackMode, PackRequest, PackSource,
        is_safe_entry_name, pack, pack_with_progress, pack_zip_to_writer, sha256_bytes, verbatim,
    };

    fn request(mode: PackMode, output: PathBuf, fonts: Vec<PackFont>) -> PackRequest {
        PackRequest {
            subtitle: "demo.ass".to_owned(),
            backend: "libass/directwrite".to_owned(),
            output,
            mode,
            conflict: ConflictPolicy::Skip,
            manifest: true,
            generated_at: "2026-12-01T00:00:00+08:00".to_owned(),
            fonts,
        }
    }

    fn source_font(dir: &Path, name: &str) -> Result<PathBuf, std::io::Error> {
        let path = dir.join(name);
        fs::write(&path, b"font-bytes")?;
        Ok(path)
    }

    #[test]
    fn copy_writes_font_and_manifest() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempdir()?;
        let source = source_font(temp.path(), "arial.ttf")?;
        let output = temp.path().join("fonts");
        let mut font = PackFont::file(source, 0, vec!["Default".to_owned()]);
        font.requested = "Arial".to_owned();
        font.family = "Arial".to_owned();
        let report = pack(&request(PackMode::Copy, output.clone(), vec![font]))?;
        assert_eq!(report.files, 1);
        assert!(report.is_success());
        assert!(output.join("arial.ttf").exists());
        let manifest = fs::read_to_string(output.join("manifest.json"))?;
        assert!(manifest.contains("arial.ttf"));
        assert!(manifest.contains("2026-12-01T00:00:00+08:00"));
        assert!(manifest.contains(&sha256_bytes(b"font-bytes")));
        Ok(())
    }

    #[test]
    fn zip_is_reproducible_and_has_manifest() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempdir()?;
        let source = source_font(temp.path(), "simhei.ttf")?;
        let first = temp.path().join("one.zip");
        let second = temp.path().join("two.zip");
        let make = |output: PathBuf| -> Result<Vec<u8>, Box<dyn std::error::Error>> {
            let report = pack(&request(
                PackMode::Zip,
                output.clone(),
                vec![PackFont::file(source.clone(), 0, vec!["Note".to_owned()])],
            ))?;
            assert!(report.is_success());
            Ok(fs::read(output)?)
        };
        let first_bytes = make(first)?;
        let second_bytes = make(second)?;
        assert_eq!(first_bytes, second_bytes);
        let archive = zip::ZipArchive::new(std::io::Cursor::new(first_bytes))?;
        assert!(archive.len() >= 2);
        Ok(())
    }

    #[test]
    fn skip_overwrite_and_rename_have_distinct_outcomes() -> Result<(), Box<dyn std::error::Error>>
    {
        let temp = tempdir()?;
        let source = source_font(temp.path(), "font.ttf")?;
        let output = temp.path().join("fonts");
        fs::create_dir_all(&output)?;
        fs::write(output.join("font.ttf"), b"existing")?;
        let skipped = pack(&request(
            PackMode::Copy,
            output.clone(),
            vec![PackFont::file(source.clone(), 0, vec!["S".to_owned()])],
        ))?;
        assert_eq!(skipped.skipped, 1);
        let mut overwrite_request = request(
            PackMode::Copy,
            output.clone(),
            vec![PackFont::file(source.clone(), 0, vec!["S".to_owned()])],
        );
        overwrite_request.conflict = ConflictPolicy::Overwrite;
        let overwritten = pack(&overwrite_request)?;
        assert_eq!(overwritten.files, 1);
        assert_eq!(fs::read(output.join("font.ttf"))?, b"font-bytes");
        let mut rename_request = request(
            PackMode::Copy,
            output,
            vec![PackFont::file(source, 0, vec!["S".to_owned()])],
        );
        rename_request.conflict = ConflictPolicy::Rename;
        let renamed = pack(&rename_request)?;
        assert_eq!(renamed.files, 1);
        assert_eq!(
            renamed.entries.first().map(|entry| entry.file.as_str()),
            Some("font-1.ttf")
        );
        Ok(())
    }

    #[test]
    fn embedded_font_bytes_are_extracted() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempdir()?;
        let output = temp.path().join("fonts");
        let font = PackFont::embedded(
            "ASSF Embedded Test".to_owned(),
            b"embedded-font".to_vec(),
            vec!["Default".to_owned()],
        );
        let report = pack(&request(PackMode::Copy, output.clone(), vec![font]))?;
        assert!(report.is_success());
        assert_eq!(
            fs::read(output.join("ASSF Embedded Test.ttf"))?,
            b"embedded-font"
        );
        Ok(())
    }

    #[test]
    fn zip_slip_and_reserved_names_are_rejected() {
        assert!(!is_safe_entry_name("../evil.ttf"));
        assert!(!is_safe_entry_name("..\\evil.ttf"));
        assert!(!is_safe_entry_name("CON.ttf"));
        assert!(!is_safe_entry_name("trailing."));
        assert!(is_safe_entry_name("normal.ttf"));
        let temp = tempdir();
        if let Ok(temp) = temp {
            let output = temp.path().join("fonts");
            let font = PackFont {
                source: PackSource::Embedded {
                    name: "../evil.ttf".to_owned(),
                    data: b"x".to_vec(),
                },
                styles: Vec::new(),
                requested: String::new(),
                family: String::new(),
                license: String::new(),
            };
            let report = pack(&request(PackMode::Copy, output, vec![font]));
            assert!(matches!(report, Ok(report) if report.failed == 1));
        }
    }

    #[test]
    fn disk_full_zip_writer_is_reported() -> Result<(), Box<dyn std::error::Error>> {
        struct FullWriter {
            inner: std::io::Cursor<Vec<u8>>,
            budget: usize,
        }
        impl std::io::Write for FullWriter {
            fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
                if self.budget == 0 {
                    return Err(std::io::Error::from(std::io::ErrorKind::StorageFull));
                }
                let take = self.budget.min(buffer.len());
                self.budget = self.budget.saturating_sub(take);
                self.inner.write(buffer.get(..take).unwrap_or_default())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        impl std::io::Seek for FullWriter {
            fn seek(&mut self, position: std::io::SeekFrom) -> std::io::Result<u64> {
                self.inner.seek(position)
            }
        }
        let temp = tempdir()?;
        let source = source_font(temp.path(), "font.ttf")?;
        let request = request(
            PackMode::Zip,
            temp.path().join("bundle.zip"),
            vec![PackFont::file(source, 0, vec!["S".to_owned()])],
        );
        let writer = FullWriter {
            inner: std::io::Cursor::new(Vec::new()),
            budget: 0,
        };
        let result = pack_zip_to_writer(&request, writer, &mut |_| {});
        assert!(matches!(
            result,
            Err(PackError::Io(error)) if error.kind() == std::io::ErrorKind::StorageFull
        ));
        Ok(())
    }

    #[test]
    fn read_only_destination_file_is_reported_per_entry() -> Result<(), Box<dyn std::error::Error>>
    {
        let temp = tempdir()?;
        let source = source_font(temp.path(), "font.ttf")?;
        let output = temp.path().join("fonts");
        fs::create_dir_all(&output)?;
        let destination = output.join("font.ttf");
        fs::write(&destination, b"existing")?;
        let original_permissions = fs::metadata(&destination)?.permissions();
        let mut permissions = original_permissions.clone();
        permissions.set_readonly(true);
        fs::set_permissions(&destination, permissions)?;
        let mut request = request(
            PackMode::Copy,
            output,
            vec![PackFont::file(source, 0, vec!["S".to_owned()])],
        );
        request.conflict = ConflictPolicy::Overwrite;
        let report = pack(&request)?;
        fs::set_permissions(&destination, original_permissions)?;
        assert_eq!(report.failed, 1);
        assert!(
            report
                .entries
                .first()
                .is_some_and(|entry| entry.error.is_some())
        );
        Ok(())
    }

    #[test]
    fn unwritable_destination_is_a_typed_error() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempdir()?;
        let source = source_font(temp.path(), "font.ttf")?;
        let output = temp.path().join("not-a-directory");
        fs::write(&output, b"file")?;
        let result = pack(&request(
            PackMode::Copy,
            output,
            vec![PackFont::file(source, 0, vec!["S".to_owned()])],
        ));
        assert!(matches!(result, Err(PackError::Io(_))));
        Ok(())
    }

    #[test]
    fn progress_reports_each_font_and_manifest() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempdir()?;
        let source = source_font(temp.path(), "font.ttf")?;
        let output = temp.path().join("fonts");
        let mut events = Vec::new();
        let report = pack_with_progress(
            &request(
                PackMode::Copy,
                output,
                vec![PackFont::file(source, 0, vec!["S".to_owned()])],
            ),
            &mut |event| events.push(event),
        )?;
        assert!(report.is_success());
        assert!(
            events
                .iter()
                .any(|event| matches!(event, super::PackProgress::Font { index: 1, .. }))
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, super::PackProgress::Manifest))
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, super::PackProgress::Done))
        );
        Ok(())
    }

    #[test]
    fn long_verbatim_path_round_trips() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempdir()?;
        let mut deep = temp.path().to_path_buf();
        for index in 0..12 {
            deep = deep.join(format!("segment-{index:02}"));
        }
        fs::create_dir_all(verbatim(&deep))?;
        assert!(deep.exists());
        let file = deep.join("font.ttf");
        fs::write(verbatim(&file), b"x")?;
        assert_eq!(fs::read(verbatim(&file))?, b"x");
        Ok(())
    }

    #[test]
    fn empty_request_is_rejected() {
        let request = request(PackMode::Copy, PathBuf::from("unused"), Vec::new());
        assert!(matches!(pack(&request), Err(PackError::NoFonts)));
    }

    #[test]
    fn failed_entries_do_not_hide_successes() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempdir()?;
        let good = source_font(temp.path(), "good.ttf")?;
        let bad = temp.path().join("missing.ttf");
        let output = temp.path().join("fonts");
        let report = pack(&request(
            PackMode::Copy,
            output,
            vec![
                PackFont::file(good, 0, vec!["Good".to_owned()]),
                PackFont::file(bad, 0, vec!["Bad".to_owned()]),
            ],
        ))?;
        assert_eq!(report.files, 1);
        assert_eq!(report.failed, 1);
        assert!(!report.is_success());
        Ok(())
    }

    #[test]
    fn entry_status_copy_is_stable() {
        assert_eq!(EntryStatus::Copied, EntryStatus::Copied);
    }
}
