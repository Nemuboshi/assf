//! GDI and DirectWrite probes.
//!
//! The functions mirror the parts of VSFilter and libass that ask Windows for
//! a face: GDI's `CreateFontIndirectW`/`GetTextFaceW` selection and
//! DirectWrite's system fallback for one code point. They return names, not
//! files; the app resolves names to files with its own font index.

use std::ptr;

use thiserror::Error;
use windows::{
    Win32::Graphics::{
        DirectWrite::{
            DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_INFORMATIONAL_STRING_WIN32_FAMILY_NAMES,
            DWRITE_READING_DIRECTION, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT, DWriteCreateFactory,
            IDWriteFactory, IDWriteFactory2, IDWriteFont, IDWriteLocalizedStrings,
            IDWriteNumberSubstitution, IDWriteTextAnalysisSource, IDWriteTextAnalysisSource_Impl,
        },
        Gdi::{
            ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateFontIndirectW,
            DEFAULT_PITCH, DeleteDC, DeleteObject, FF_DONTCARE, FONT_CHARSET, GetGlyphIndicesW,
            GetTextFaceW, HDC, HGDIOBJ, LOGFONTW, OUT_TT_PRECIS, SelectObject,
        },
    },
    core::{Interface, PCWSTR, implement},
};

/// A failure while asking Windows for a font.
#[derive(Debug, Error)]
pub enum ProbeError {
    /// No memory device context could be created.
    #[error("GDI: CreateCompatibleDC failed")]
    NoDeviceContext,
    /// GDI refused the requested font.
    #[error("GDI: CreateFontIndirectW failed")]
    CreateFont,
    /// The font could not be selected into the device context.
    #[error("GDI: SelectObject failed")]
    SelectFont,
    /// GDI did not report the selected face.
    #[error("GDI: GetTextFaceW failed")]
    FaceName,
    /// A supplied string contained an interior NUL.
    #[error("name contains an interior NUL")]
    InteriorNul,
    /// DirectWrite could not be initialized.
    #[error("DirectWrite: {0}")]
    DirectWrite(String),
    /// The code point is not represented by a single UTF-16 unit pair.
    #[error("invalid code point for UTF-16")]
    InvalidCodePoint,
}

/// The face GDI actually selected for a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceSelection {
    /// The requested family.
    pub requested: String,
    /// The face name GDI reports for the selection.
    pub actual: String,
    /// The Windows charset byte used for the request.
    pub charset: u8,
}

/// How DirectWrite matched a requested name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    /// The request matched a family name.
    Family,
    /// The request matched the full name.
    FullName,
    /// The request matched the PostScript name (CFF outlines only).
    Postscript,
}

/// One face matched by DirectWrite's own name table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontMatch {
    /// Family name.
    pub family: String,
    /// Full name.
    pub full_name: String,
    /// PostScript name.
    pub postscript_name: String,
    /// File path.
    pub path: std::path::PathBuf,
    /// Face index inside the file.
    pub face_index: u32,
    /// Weight class.
    pub weight: u16,
    /// Whether the face is italic or oblique.
    pub italic: bool,
    /// Which name matched.
    pub matched_by: MatchKind,
}

/// Finds the first DirectWrite face whose family, full or PostScript name
/// matches one of `names`.
///
/// This is the provider's lazy `match_fonts` retry. It asks DirectWrite's own
/// family index first: one lookup per name, and the index knows every
/// localized family name, so `SimSun` finds the family DirectWrite reports as
/// `宋体`. Only when no name is a family does it walk face metadata for a full
/// or PostScript name match, and that walk runs once, not twice.
#[must_use]
pub fn find_face(names: &[&str]) -> Option<FontMatch> {
    let collection = dwrote::FontCollection::system();
    if let Some(found) = find_family(&collection, names) {
        return Some(found);
    }
    find_full_or_postscript(&collection, names)
}

/// DirectWrite's family index: a hash lookup, not a scan.
fn find_family(collection: &dwrote::FontCollection, names: &[&str]) -> Option<FontMatch> {
    for name in names {
        let Ok(Some(family)) = collection.font_family_by_name(name) else {
            continue;
        };
        let family_name = family.family_name().unwrap_or_default();
        for index in 0..family.get_font_count() {
            let Ok(font) = family.font(index) else {
                continue;
            };
            let full_name = font
                .informational_string(dwrote::InformationalStringId::FullName)
                .unwrap_or_default();
            if let Some(found) =
                build_match(&font, family_name.clone(), full_name, MatchKind::Family)
            {
                return Some(found);
            }
        }
    }
    None
}

/// One pass over every face for a full or PostScript name match.
///
/// A family or full name wins over a PostScript name wherever it appears, so
/// the first PostScript candidate is held until the scan ends.
fn find_full_or_postscript(
    collection: &dwrote::FontCollection,
    names: &[&str],
) -> Option<FontMatch> {
    let mut postscript_candidate: Option<FontMatch> = None;
    for family in collection.families_iter() {
        let family_name = family.family_name().unwrap_or_default();
        for index in 0..family.get_font_count() {
            let Ok(font) = family.font(index) else {
                continue;
            };
            let full_name = font
                .informational_string(dwrote::InformationalStringId::FullName)
                .unwrap_or_default();
            let win32_family = font
                .informational_string(dwrote::InformationalStringId::Win32FamilyNames)
                .unwrap_or_default();
            let family_match = names.iter().any(|name| {
                family_name.eq_ignore_ascii_case(name) || win32_family.eq_ignore_ascii_case(name)
            });
            let full_match = names
                .iter()
                .any(|name| full_name.eq_ignore_ascii_case(name));
            if !family_match && !full_match {
                let Some(matched) = postscript_match(&font, &family_name, full_name, names) else {
                    continue;
                };
                if postscript_candidate.is_none() {
                    postscript_candidate = Some(matched);
                }
                continue;
            }
            let kind = if family_match {
                MatchKind::Family
            } else {
                MatchKind::FullName
            };
            if let Some(found) = build_match(&font, family_name.clone(), full_name, kind) {
                return Some(found);
            }
        }
    }
    postscript_candidate
}

/// The match when this face's PostScript name is one of `names` and its
/// outlines are CFF; libass treats PostScript names as SFNT-irrelevant.
fn postscript_match(
    font: &dwrote::Font,
    family_name: &str,
    full_name: String,
    names: &[&str],
) -> Option<FontMatch> {
    let postscript_name = font
        .informational_string(dwrote::InformationalStringId::PostscriptName)
        .unwrap_or_default();
    if postscript_name.is_empty()
        || !names
            .iter()
            .any(|name| postscript_name.eq_ignore_ascii_case(name))
    {
        return None;
    }
    let matched = build_match(
        font,
        family_name.to_owned(),
        full_name,
        MatchKind::Postscript,
    )?;
    has_postscript_outlines(&matched.path, matched.face_index).then_some(matched)
}

fn build_match(
    font: &dwrote::Font,
    family: String,
    full_name: String,
    matched_by: MatchKind,
) -> Option<FontMatch> {
    let postscript_name = font
        .informational_string(dwrote::InformationalStringId::PostscriptName)
        .unwrap_or_default();
    let face = font.create_font_face();
    let path = face
        .files()
        .ok()
        .and_then(|files| files.first().and_then(|file| file.font_file_path().ok()))?;
    let italic = !matches!(font.style(), dwrote::FontStyle::Normal);
    let canonical_postscript =
        canonical_postscript(&path, face.get_index()).unwrap_or(postscript_name);
    Some(FontMatch {
        family,
        full_name,
        postscript_name: canonical_postscript,
        path,
        face_index: face.get_index(),
        weight: u16::try_from(font.weight().to_u32()).unwrap_or(400),
        italic,
        matched_by,
    })
}

fn canonical_postscript(path: &std::path::Path, face_index: u32) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let parsed = ttf_parser::Face::parse(&bytes, face_index).ok()?;
    let mut mac = String::new();
    let mut other = String::new();
    for name in parsed.names() {
        if name.name_id != ttf_parser::name_id::POST_SCRIPT_NAME {
            continue;
        }
        let value = name.to_string().or_else(|| {
            (name.platform_id == ttf_parser::PlatformId::Macintosh).then(|| {
                name.name
                    .iter()
                    .map(|byte| char::from(*byte))
                    .collect::<String>()
            })
        });
        let Some(value) = value else {
            continue;
        };
        if name.platform_id == ttf_parser::PlatformId::Macintosh && mac.is_empty() {
            mac = value;
        } else if other.is_empty() {
            other = value;
        }
    }
    if mac.is_empty() {
        (!other.is_empty()).then_some(other)
    } else {
        Some(mac)
    }
}

fn has_postscript_outlines(path: &std::path::Path, face_index: u32) -> bool {
    std::fs::read(path).is_ok_and(|bytes| {
        ttf_parser::Face::parse(&bytes, face_index)
            .is_ok_and(|parsed| parsed.tables().cff.is_some() || parsed.tables().cff2.is_some())
    })
}

/// Selects the face GDI would use for `family` with `charset`.
///
/// The request mirrors classic `VSFilter`: `OUT_TT_PRECIS`,
/// `ANTIALIASED_QUALITY`, `DEFAULT_PITCH | FF_DONTCARE`, a sentinel height and
/// the style's weight/italic bit. GDI substitutes silently when `family` is
/// absent, so the returned actual face can differ from the request.
///
/// # Errors
///
/// Returns [`ProbeError`] when GDI cannot create or select the font, or when
/// `family` contains an interior NUL.
pub fn select_face(
    family: &str,
    charset: u8,
    weight: u16,
    italic: bool,
) -> Result<FaceSelection, ProbeError> {
    let wide = wide_z(family)?;
    let mut logfont = LOGFONTW {
        lfHeight: -48,
        lfWeight: i32::from(weight),
        lfItalic: u8::from(italic),
        lfUnderline: 0,
        lfStrikeOut: 0,
        lfCharSet: FONT_CHARSET(charset),
        lfOutPrecision: OUT_TT_PRECIS,
        lfClipPrecision: CLIP_DEFAULT_PRECIS,
        lfQuality: ANTIALIASED_QUALITY,
        lfPitchAndFamily: DEFAULT_PITCH.0 | FF_DONTCARE.0,
        ..Default::default()
    };
    copy_face_name(&wide, &mut logfont.lfFaceName);
    let actual = select_logfont(&logfont)?;
    Ok(FaceSelection {
        requested: family.to_owned(),
        actual,
        charset,
    })
}

/// Reports which of `chars` the selected GDI face contains.
///
/// # Errors
///
/// Returns [`ProbeError`] when GDI cannot create or select the font.
pub fn covered_chars(
    family: &str,
    charset: u8,
    weight: u16,
    italic: bool,
    chars: &[char],
) -> Result<Vec<(char, bool)>, ProbeError> {
    let wide = wide_z(family)?;
    let mut logfont = LOGFONTW {
        lfHeight: -48,
        lfWeight: i32::from(weight),
        lfItalic: u8::from(italic),
        lfUnderline: 0,
        lfStrikeOut: 0,
        lfCharSet: FONT_CHARSET(charset),
        lfOutPrecision: OUT_TT_PRECIS,
        lfClipPrecision: CLIP_DEFAULT_PRECIS,
        lfQuality: ANTIALIASED_QUALITY,
        lfPitchAndFamily: DEFAULT_PITCH.0 | FF_DONTCARE.0,
        ..Default::default()
    };
    copy_face_name(&wide, &mut logfont.lfFaceName);
    with_selected_face(&logfont, |hdc| {
        let mut result = Vec::with_capacity(chars.len());
        for character in chars {
            let unit =
                u16::try_from(u32::from(*character)).map_err(|_| ProbeError::InvalidCodePoint)?;
            let text = [unit];
            let mut glyph = 0_u16;
            // SAFETY: `hdc` is a live memory DC with a selected font, `text`
            // points to one initialized UTF-16 unit, and `glyph` is a valid
            // out pointer for one glyph index.
            let missing = unsafe {
                GetGlyphIndicesW(
                    hdc,
                    PCWSTR::from_raw(text.as_ptr()),
                    1,
                    ptr::from_mut(&mut glyph),
                    0,
                )
            };
            result.push((*character, missing != u32::MAX && glyph != 0));
        }
        Ok(result)
    })
}

/// Asks DirectWrite's system fallback which family covers `character`.
///
/// This mirrors `ass_directwrite.c`'s `get_fallback`: a layout with Arial,
/// weight 500, normal style, then the first Win32 family name of the mapped
/// font. The result is only returned when the mapped font really has the
/// code point.
#[must_use]
pub fn fallback_family(character: char) -> Option<String> {
    fallback_family_inner(character).ok().flatten()
}

fn fallback_family_inner(character: char) -> Result<Option<String>, ProbeError> {
    let code = u32::from(character);
    let units = encode_utf16(character).ok_or(ProbeError::InvalidCodePoint)?;
    // SAFETY: `DWriteCreateFactory` is called with the documented shared
    // factory type and a valid interface IID; `IDWriteFactory` owns the
    // returned COM reference.
    let factory: IDWriteFactory = unsafe {
        DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
            .map_err(|error| ProbeError::DirectWrite(error.to_string()))?
    };
    // SAFETY: `IDWriteFactory2` is a documented extension of the shared
    // factory created above; `cast` checks the IID before returning.
    let factory2: IDWriteFactory2 = factory
        .cast()
        .map_err(|error| ProbeError::DirectWrite(error.to_string()))?;
    // SAFETY: the factory is live; `GetSystemFontFallback` returns a COM
    // reference owned by this function.
    let fallback = unsafe { factory2.GetSystemFontFallback() }
        .map_err(|error| ProbeError::DirectWrite(error.to_string()))?;
    let source: IDWriteTextAnalysisSource = SingleCharSource {
        text: units.to_vec(),
    }
    .into();
    let mut mapped_length = 0_u32;
    let mut mapped_font: Option<IDWriteFont> = None;
    let mut scale = 1.0_f32;
    // SAFETY: `source` is a valid `IDWriteTextAnalysisSource` for the call,
    // `None` asks DirectWrite for the system collection, and every out
    // pointer points to initialized stack storage.
    unsafe {
        fallback
            .MapCharacters(
                &source,
                0,
                u32::try_from(units.len()).map_err(|_| ProbeError::InvalidCodePoint)?,
                None,
                PCWSTR::null(),
                DWRITE_FONT_WEIGHT_MEDIUM,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                ptr::from_mut(&mut mapped_length),
                ptr::from_mut(&mut mapped_font),
                ptr::from_mut(&mut scale),
            )
            .map_err(|error| ProbeError::DirectWrite(error.to_string()))?;
    }
    let Some(font) = mapped_font else {
        return Ok(None);
    };
    // SAFETY: `font` is a live COM reference.
    let has_character = unsafe {
        font.HasCharacter(code)
            .map_err(|error| ProbeError::DirectWrite(error.to_string()))?
            .as_bool()
    };
    if !has_character {
        return Ok(None);
    }
    // SAFETY: `font` is live; `GetInformationalStrings` returns an owned
    // localized-string reference in `names` when `exists` is true.
    let names = unsafe {
        let mut names: Option<IDWriteLocalizedStrings> = None;
        let mut exists = windows::core::BOOL::default();
        font.GetInformationalStrings(
            DWRITE_INFORMATIONAL_STRING_WIN32_FAMILY_NAMES,
            ptr::from_mut(&mut names),
            ptr::from_mut(&mut exists),
        )
        .map_err(|error| ProbeError::DirectWrite(error.to_string()))?;
        if exists.as_bool() { names } else { None }
    };
    let names = if let Some(names) = names {
        names
    } else {
        // SAFETY: `font` is live; `GetFontFamily` returns an owned
        // family reference, and `GetFamilyNames` an owned names reference.
        let family = unsafe { font.GetFontFamily() }
            .map_err(|error| ProbeError::DirectWrite(error.to_string()))?;
        unsafe { family.GetFamilyNames() }
            .map_err(|error| ProbeError::DirectWrite(error.to_string()))?
    };
    let family = read_first_name(&names).ok_or(ProbeError::DirectWrite(
        "fallback family has no name".to_owned(),
    ))?;
    Ok(Some(family))
}

/// `IDWriteTextAnalysisSource` for one code point.
#[implement(IDWriteTextAnalysisSource)]
struct SingleCharSource {
    text: Vec<u16>,
}

impl IDWriteTextAnalysisSource_Impl for SingleCharSource_Impl {
    fn GetTextAtPosition(
        &self,
        textposition: u32,
        textstring: *mut *mut u16,
        textlength: *mut u32,
    ) -> windows::core::Result<()> {
        let position = usize::try_from(textposition).unwrap_or(self.text.len());
        if position >= self.text.len() {
            // SAFETY: the caller provided valid out pointers.
            unsafe {
                *textstring = ptr::null_mut();
                *textlength = 0;
            }
            return Ok(());
        }
        let remaining = self.text.len().saturating_sub(position);
        // SAFETY: `text` outlives the call and `position` is in bounds.
        let ptr = unsafe { self.text.as_ptr().add(position) }.cast_mut();
        // SAFETY: the caller provided valid out pointers.
        unsafe {
            *textstring = ptr;
            *textlength = u32::try_from(remaining).unwrap_or(0);
        }
        Ok(())
    }

    fn GetTextBeforePosition(
        &self,
        _textposition: u32,
        textstring: *mut *mut u16,
        textlength: *mut u32,
    ) -> windows::core::Result<()> {
        // SAFETY: the caller provided valid out pointers.
        unsafe {
            *textstring = ptr::null_mut();
            *textlength = 0;
        }
        Ok(())
    }

    fn GetParagraphReadingDirection(&self) -> DWRITE_READING_DIRECTION {
        DWRITE_READING_DIRECTION_LEFT_TO_RIGHT
    }

    fn GetLocaleName(
        &self,
        _textposition: u32,
        textlength: *mut u32,
        localename: *mut *mut u16,
    ) -> windows::core::Result<()> {
        // SAFETY: the caller provided valid out pointers.
        unsafe {
            *textlength = 0;
            *localename = ptr::null_mut();
        }
        Ok(())
    }

    fn GetNumberSubstitution(
        &self,
        _textposition: u32,
        textlength: *mut u32,
        numbersubstitution: windows::core::OutRef<'_, IDWriteNumberSubstitution>,
    ) -> windows::core::Result<()> {
        // SAFETY: the caller provided a valid out pointer.
        unsafe {
            *textlength = 0;
        }
        let _ = numbersubstitution.write(None);
        Ok(())
    }
}

fn select_logfont(logfont: &LOGFONTW) -> Result<String, ProbeError> {
    with_selected_face(logfont, |hdc| {
        let mut buffer = [0_u16; 64];
        // SAFETY: `hdc` is a live memory DC with a selected font; the buffer
        // is initialized and its length is passed to GDI.
        let length = unsafe { GetTextFaceW(hdc, Some(&mut buffer)) };
        if length <= 0 {
            return Err(ProbeError::FaceName);
        }
        let length = usize::try_from(length).map_err(|_| ProbeError::FaceName)?;
        let end = length.saturating_sub(1).min(buffer.len());
        let name = String::from_utf16_lossy(buffer.get(..end).unwrap_or(&[]));
        if name.is_empty() {
            return Err(ProbeError::FaceName);
        }
        Ok(name)
    })
}

fn with_selected_face<T>(
    logfont: &LOGFONTW,
    action: impl FnOnce(HDC) -> Result<T, ProbeError>,
) -> Result<T, ProbeError> {
    // SAFETY: `CreateCompatibleDC(None)` returns a fresh memory DC or null.
    let hdc = unsafe { CreateCompatibleDC(None) };
    if hdc.0.is_null() {
        return Err(ProbeError::NoDeviceContext);
    }
    // SAFETY: `logfont` is a fully initialized LOGFONTW.
    let font = unsafe { CreateFontIndirectW(logfont) };
    if font.0.is_null() {
        // SAFETY: `hdc` was created above and is not used after this point.
        unsafe {
            let _ = DeleteDC(hdc);
        }
        return Err(ProbeError::CreateFont);
    }
    // SAFETY: both handles are live; `SelectObject` returns the previous
    // object, which may be null but is restored below.
    let previous = unsafe { SelectObject(hdc, HGDIOBJ(font.0)) };
    if previous.0.is_null() {
        // SAFETY: the font and DC are live and owned by this function.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(font.0));
            let _ = DeleteDC(hdc);
        }
        return Err(ProbeError::SelectFont);
    }
    let result = action(hdc);
    // SAFETY: restore the previous object before deleting the font; all
    // handles are live and owned by this function.
    unsafe {
        let _ = SelectObject(hdc, previous);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteDC(hdc);
    }
    result
}

fn read_first_name(names: &IDWriteLocalizedStrings) -> Option<String> {
    // SAFETY: `names` is a live COM reference.
    let length = unsafe { names.GetStringLength(0) }.ok()?;
    let mut buffer = vec![0_u16; usize::try_from(length).ok()?.checked_add(1)?];
    // SAFETY: the buffer is sized from GDI/DirectWrite's reported length and
    // is writable for exactly that many units plus the terminator.
    unsafe { names.GetString(0, &mut buffer) }.ok()?;
    let end = usize::try_from(length).ok()?;
    Some(String::from_utf16_lossy(buffer.get(..end).unwrap_or(&[])))
}

fn wide_z(value: &str) -> Result<Vec<u16>, ProbeError> {
    let mut wide = Vec::with_capacity(value.len().saturating_add(1));
    wide.extend(value.encode_utf16());
    if wide.contains(&0) {
        return Err(ProbeError::InteriorNul);
    }
    wide.push(0);
    Ok(wide)
}

fn copy_face_name(wide: &[u16], destination: &mut [u16; 32]) {
    let copy_len = wide.len().min(destination.len().saturating_sub(1)).min(
        wide.iter()
            .position(|unit| *unit == 0)
            .unwrap_or(wide.len()),
    );
    if let (Some(target), Some(source)) = (destination.get_mut(..copy_len), wide.get(..copy_len)) {
        target.copy_from_slice(source);
    }
    if let Some(last) = destination.last_mut() {
        *last = 0;
    }
}

fn encode_utf16(character: char) -> Option<[u16; 2]> {
    let mut buffer = [0_u16; 2];
    let encoded = character.encode_utf16(&mut buffer);
    if encoded.len() > 2 {
        return None;
    }
    Some(*encoded.first()?).map(|_| {
        let mut out = [0_u16; 2];
        if let Some(slice) = out.get_mut(..encoded.len()) {
            slice.copy_from_slice(encoded);
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::{covered_chars, fallback_family, select_face};
    use std::path::Path;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn gdi_selects_arial_and_reports_its_face() -> TestResult {
        let selected = select_face("Arial", 0, 400, false)?;
        assert!(!selected.actual.is_empty(), "GDI reported no face name");
        assert_eq!(selected.charset, 0);
        Ok(())
    }

    #[test]
    fn gdi_marks_han_missing_in_arial() -> TestResult {
        let covered = covered_chars("Arial", 0, 400, false, &['A', '中'])?;
        assert_eq!(covered.first(), Some(&('A', true)));
        assert_eq!(covered.get(1), Some(&('中', false)));
        Ok(())
    }

    #[test]
    fn directwrite_falls_back_for_han() -> TestResult {
        let family = fallback_family('中').ok_or("DirectWrite has no Han fallback")?;
        assert!(!family.is_empty(), "DirectWrite fallback has no family");
        Ok(())
    }

    /// On a localized Windows the family DirectWrite reports can be the
    /// localized name (`宋体`) while the font file also carries an English
    /// family name (`SimSun`). The family index must resolve both to one file.
    #[test]
    fn directwrite_family_index_resolves_localized_and_english_names() -> TestResult {
        let collection = dwrote::FontCollection::system();
        for family in collection.families_iter() {
            let localized = family.family_name().unwrap_or_default();
            let Ok(font) = family.font(0) else {
                continue;
            };
            let face = font.create_font_face();
            let Some(path) = face
                .files()
                .ok()
                .and_then(|files| files.first().and_then(|file| file.font_file_path().ok()))
            else {
                continue;
            };
            let Some(english) = other_family_name(&path, face.get_index(), &localized) else {
                continue;
            };
            let by_english =
                super::find_face(&[english.as_str()]).ok_or("English family name is not found")?;
            let by_local = super::find_face(&[localized.as_str()])
                .ok_or("Localized family name is not found")?;
            assert_eq!(by_english.path, by_local.path);
            assert_eq!(by_english.face_index, by_local.face_index);
            return Ok(());
        }
        Ok(())
    }

    /// A Windows-platform family name in the file's name table that differs
    /// from the localized one, read with `ttf-parser` so the test does not
    /// depend on DirectWrite's localization.
    fn other_family_name(path: &Path, face_index: u32, localized: &str) -> Option<String> {
        let bytes = std::fs::read(path).ok()?;
        let parsed = ttf_parser::Face::parse(&bytes, face_index).ok()?;
        parsed
            .names()
            .into_iter()
            .filter(|name| {
                name.name_id == ttf_parser::name_id::FAMILY
                    && name.platform_id == ttf_parser::PlatformId::Windows
            })
            .filter_map(|name| name.to_string())
            .find(|name| !name.eq_ignore_ascii_case(localized))
    }

    #[test]
    fn directwrite_finds_faces_by_family_full_and_postscript_name() -> TestResult {
        let by_family = super::find_face(&["Arial"]).ok_or("Arial is not installed")?;
        assert!(!by_family.path.as_os_str().is_empty());
        assert!(by_family.path.exists());
        let by_full = super::find_face(&[by_family.full_name.as_str()])
            .ok_or("Arial's own full name is not found")?;
        assert!(by_full.family.eq_ignore_ascii_case("Arial"));
        if !by_family.postscript_name.is_empty() {
            // Arial has TrueType outlines, so libass does not consider its
            // PostScript name a match; only full names count for SFNT.
            assert!(
                super::find_face(&[by_family.postscript_name.as_str()]).is_none(),
                "TrueType PostScript names must not match"
            );
        }
        Ok(())
    }
}
