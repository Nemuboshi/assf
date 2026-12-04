//! Classify subtitle characters into writing systems for the coverage panel.
//!
//! The design (§5.3) wants a plain-text line naming the scripts a style's text
//! uses ("拉丁字母、汉字、日文假名"), not a row of badges. This module only
//! buckets code points; it makes no claim about ligatures or GSUB.

use std::collections::BTreeSet;

/// One writing system a set of characters touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Script {
    /// Latin letters and digits.
    Latin,
    /// Han ideographs (CJK unified ideographs and compatibility blocks).
    Han,
    /// Japanese hiragana and katakana.
    Kana,
    /// Korean hangul syllables and jamo.
    Hangul,
    /// Greek letters.
    Greek,
    /// Cyrillic letters.
    Cyrillic,
    /// Everything else (punctuation, symbols, emoji).
    Symbols,
}

impl Script {
    /// Chinese label used by the inspector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Latin => "拉丁字母",
            Self::Han => "汉字",
            Self::Kana => "日文假名",
            Self::Hangul => "韩文",
            Self::Greek => "希腊字母",
            Self::Cyrillic => "西里尔字母",
            Self::Symbols => "符号",
        }
    }

    /// All scripts in display order.
    pub const ALL: [Self; 7] = [
        Self::Latin,
        Self::Han,
        Self::Kana,
        Self::Hangul,
        Self::Greek,
        Self::Cyrillic,
        Self::Symbols,
    ];
}

/// The scripts present in `chars`, in [`Script::ALL`] order.
#[must_use]
pub fn scripts(chars: &BTreeSet<char>) -> Vec<Script> {
    let mut seen = [false; Script::ALL.len()];
    for character in chars {
        if character.is_whitespace() || character.is_control() {
            continue;
        }
        if let Some(index) = Script::ALL
            .iter()
            .position(|script| *script == classify(*character))
            && let Some(slot) = seen.get_mut(index)
        {
            *slot = true;
        }
    }
    Script::ALL
        .iter()
        .enumerate()
        .filter(|(index, _)| seen.get(*index).copied().unwrap_or(false))
        .map(|(_, script)| *script)
        .collect()
}

/// The scripts present in `chars` as one Chinese label line.
#[must_use]
pub fn script_line(chars: &BTreeSet<char>) -> String {
    let labels = scripts(chars)
        .into_iter()
        .map(Script::label)
        .collect::<Vec<_>>();
    if labels.is_empty() {
        "无".to_owned()
    } else {
        labels.join("、")
    }
}

/// Buckets one character into a script.
#[must_use]
pub fn classify(character: char) -> Script {
    let code = u32::from(character);
    match code {
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F => Script::Han,
        0x3040..=0x30FF | 0xFF66..=0xFF9D | 0x31F0..=0x31FF => Script::Kana,
        0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F => Script::Hangul,
        0x0370..=0x03FF | 0x1F00..=0x1FFF => Script::Greek,
        0x0400..=0x052F | 0x2DE0..=0x2DFF => Script::Cyrillic,
        0x0041..=0x005A | 0x0061..=0x007A | 0x0030..=0x0039 | 0x00C0..=0x024F => Script::Latin,
        _ => Script::Symbols,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Script, classify, script_line, scripts};

    #[test]
    fn classify_representative_characters() {
        assert_eq!(classify('A'), Script::Latin);
        assert_eq!(classify('永'), Script::Han);
        assert_eq!(classify('あ'), Script::Kana);
        assert_eq!(classify('ア'), Script::Kana);
        assert_eq!(classify('가'), Script::Hangul);
        assert_eq!(classify('Ω'), Script::Greek);
        assert_eq!(classify('Ж'), Script::Cyrillic);
        assert_eq!(classify('！'), Script::Symbols);
    }

    #[test]
    fn script_line_orders_and_joins() {
        let chars: BTreeSet<char> = "你Aあ가ΩЖ！".chars().collect();
        assert_eq!(
            script_line(&chars),
            "拉丁字母、汉字、日文假名、韩文、希腊字母、西里尔字母、符号"
        );
    }

    #[test]
    fn empty_and_whitespace_have_no_scripts() {
        let chars: BTreeSet<char> = " \t\n".chars().collect();
        assert_eq!(scripts(&chars), Vec::new());
        assert_eq!(script_line(&chars), "无");
    }
}
