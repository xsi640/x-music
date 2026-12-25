use std::fs;
use std::path::{Path, PathBuf};

use x_music_core::LyricLine;

use crate::error::{EngineError, Result};

/// Parsed lyric content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedLyrics {
    /// Time-synced lyrics sorted by `at_ms`.
    pub synced: Vec<LyricLine>,
    /// Plain, unsynchronized lyrics when no timestamp is present.
    pub unsynced: Option<String>,
    /// Global `[offset:...]` value in milliseconds (already applied to `synced`).
    pub offset_ms: i64,
}

impl ParsedLyrics {
    pub fn is_empty(&self) -> bool {
        self.synced.is_empty() && self.unsynced.is_none()
    }
}

/// Decode lyric file bytes. Handles UTF-8 (with/without BOM), UTF-16 BOMs and
/// falls back to GB18030 for legacy Chinese `.lrc` files.
pub fn decode_lyrics_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (decoded, _, _) = encoding_rs::UTF_16LE.decode(&bytes[2..]);
        return decoded.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (decoded, _, _) = encoding_rs::UTF_16BE.decode(&bytes[2..]);
        return decoded.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => {
            let (decoded, _, _) = encoding_rs::GB18030.decode(bytes);
            decoded.into_owned()
        }
    }
}

pub fn read_lyrics_file(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    Ok(decode_lyrics_bytes(&bytes))
}

/// Parse LRC or plain lyric text.
///
/// Supported:
/// - `[mm:ss]`, `[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss:xx]`
/// - multiple timestamps on one line: `[00:10.00][01:20.00]text`
/// - metadata tags (`[ti:...]`, `[ar:...]`, `[offset:...]`, ...)
/// - enhanced LRC word timestamps (`<mm:ss.xx>`) are stripped
/// - duplicate timestamps collapse into original + translation
/// - plain text without timestamps becomes `unsynced`
pub fn parse_lyrics_text(text: &str) -> ParsedLyrics {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let offset_ms = extract_offset(&normalized);

    let mut raw: Vec<(i64, usize, String)> = Vec::new();
    let mut order = 0usize;

    for line in normalized.lines() {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() {
            continue;
        }

        let mut rest = line;
        let mut timestamps: Vec<i64> = Vec::new();
        loop {
            let trimmed = rest.trim_start();
            if !trimmed.starts_with('[') {
                rest = trimmed;
                break;
            }
            let Some(end) = trimmed.find(']') else {
                rest = trimmed;
                break;
            };
            let token = &trimmed[1..end];
            if let Some(ms) = parse_timestamp_token(token) {
                timestamps.push(ms);
                rest = &trimmed[end + 1..];
            } else if is_metadata_token(token) {
                rest = &trimmed[end + 1..];
            } else {
                rest = trimmed;
                break;
            }
        }

        if timestamps.is_empty() {
            continue;
        }

        let lyric = strip_enhanced_timestamps(rest).trim().to_owned();
        if lyric.is_empty() {
            continue;
        }

        for ms in timestamps {
            let shifted = ms.saturating_add(offset_ms).max(0);
            raw.push((shifted, order, lyric.clone()));
            order += 1;
        }
    }

    if raw.is_empty() {
        let unsynced = normalized.trim();
        return ParsedLyrics {
            synced: Vec::new(),
            unsynced: (!unsynced.is_empty()).then(|| unsynced.to_owned()),
            offset_ms,
        };
    }

    raw.sort_by_key(|(ms, order, _)| (*ms, *order));

    let mut synced: Vec<LyricLine> = Vec::with_capacity(raw.len());
    for (ms, _, text) in raw {
        if let Some(last) = synced.last_mut() {
            let at_ms = ms.min(u32::MAX as i64) as u32;
            if last.at_ms == at_ms {
                if last.original == text {
                    continue;
                }
                if last.translation.is_none() {
                    last.translation = Some(text);
                    continue;
                }
            }
        }
        synced.push(LyricLine {
            at_ms: ms.min(u32::MAX as i64) as u32,
            original: text,
            translation: None,
        });
    }

    ParsedLyrics {
        synced,
        unsynced: None,
        offset_ms,
    }
}

/// Merge a translation lyric document into an existing synchronized document.
///
/// Lines are paired by exact timestamp first, then by nearest timestamp within
/// 120 ms when a line's own translation is absent.
pub fn merge_translations(original: &mut [LyricLine], translation: &[LyricLine]) {
    if original.is_empty() || translation.is_empty() {
        return;
    }
    let mut consumed = vec![false; translation.len()];
    let mut j = 0usize;
    for line in original.iter_mut() {
        if line.translation.is_some() {
            continue;
        }
        let target = line.at_ms as i64;
        while j < translation.len() && (translation[j].at_ms as i64) + 120 < target {
            j += 1;
        }
        // Try exact timestamp from slightly earlier position too.
        let start = j.saturating_sub(1);
        for (index, candidate) in translation
            .iter()
            .enumerate()
            .skip(start)
            .take(3)
        {
            if !consumed[index]
                && (candidate.at_ms as i64 - target).abs() <= 120
                && !candidate.original.trim().is_empty()
            {
                consumed[index] = true;
                line.translation = Some(candidate.original.clone());
                break;
            }
        }
    }
}

fn extract_offset(text: &str) -> i64 {
    let mut offset = 0i64;
    for line in text.lines() {
        let mut rest = line.trim();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                break;
            };
            let token = &rest[1..end];
            if let Some((key, value)) = token.split_once(':') {
                if key.trim().eq_ignore_ascii_case("offset") {
                    let cleaned = value.trim().trim_start_matches('+');
                    if let Ok(parsed) = cleaned.parse::<i64>() {
                        offset = parsed;
                    }
                }
            }
            rest = rest[end + 1..].trim_start();
        }
    }
    offset
}

fn is_metadata_token(token: &str) -> bool {
    match token.split_once(':') {
        Some((key, _)) => !key.is_empty() && !key.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

fn parse_timestamp_token(token: &str) -> Option<i64> {
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    // Reject metadata-looking values such as `offset:10`.
    if token
        .chars()
        .any(|c| !(c.is_ascii_digit() || c == ':' || c == '.' || c == ','))
    {
        return None;
    }

    let parts: Vec<&str> = token.split(':').collect();
    match parts.as_slice() {
        [minutes, seconds] => {
            let minutes = parse_u64(minutes)?;
            let (seconds_whole, frac_ms) = parse_seconds_fraction(seconds)?;
            let total_seconds = minutes.checked_mul(60)?.checked_add(seconds_whole)?;
            let total_ms = total_seconds
                .checked_mul(1000)?
                .checked_add(frac_ms)?;
            let total_ms = i64::try_from(total_ms).ok()?;
            Some(total_ms)
        }
        [minutes, seconds, hundredths] => {
            // Legacy `[mm:ss:xx]` form. Reject if the last component is too long.
            if hundredths.len() > 3 || seconds.contains('.') || seconds.contains(',') {
                return None;
            }
            let minutes = parse_u64(minutes)?;
            let seconds = parse_u64(seconds)?;
            let frac_ms = frac_to_ms(hundredths)?;
            let total_seconds = minutes.checked_mul(60)?.checked_add(seconds)?;
            let total_ms = total_seconds
                .checked_mul(1000)?
                .checked_add(frac_ms)?;
            let total_ms = i64::try_from(total_ms).ok()?;
            Some(total_ms)
        }
        _ => None,
    }
}

fn parse_u64(value: &str) -> Option<u64> {
    if value.is_empty() || !value.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    value.parse::<u64>().ok()
}

fn parse_seconds_fraction(value: &str) -> Option<(u64, u64)> {
    let value = value.trim();
    if let Some((whole, frac)) = value.split_once('.').or_else(|| value.split_once(',')) {
        Some((parse_u64(whole)?, frac_to_ms(frac)?))
    } else {
        Some((parse_u64(value)?, 0))
    }
}

fn frac_to_ms(frac: &str) -> Option<u64> {
    if frac.is_empty() {
        return Some(0);
    }
    if !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let digits: String = frac.chars().take(3).collect();
    let mut value = digits.parse::<u64>().ok()?;
    for _ in digits.len()..3 {
        value *= 10;
    }
    Some(value)
}

fn strip_enhanced_timestamps(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        output.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('>') {
            let inner = &after[..end];
            if parse_timestamp_token(inner).is_some() {
                rest = &after[end + 1..];
                continue;
            }
        }
        output.push('<');
        rest = after;
    }
    output.push_str(rest);
    output
}

/// Locate a sidecar lyric file for an audio file.
///
/// Preference order: `.lrc`, then `.txt` (both matched case-insensitively).
pub fn find_sidecar_lyrics(audio_path: &Path) -> Option<PathBuf> {
    find_sidecar_with_extensions(audio_path, &["lrc", "txt"])
}

/// Locate an optional separate translation lyric file, e.g.
/// `song.trans.lrc` or `song.translation.lrc`.
pub fn find_translation_lyrics(audio_path: &Path) -> Option<PathBuf> {
    let stem = audio_path.file_stem()?.to_string_lossy();
    let dir = audio_path.parent()?;
    let wanted = [
        format!("{stem}.trans.lrc"),
        format!("{stem}.translation.lrc"),
        format!("{stem}.zh.lrc"),
    ];
    let entries = fs::read_dir(dir).ok()?;
    let mut found: Option<PathBuf> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if wanted.iter().any(|candidate| candidate.to_ascii_lowercase() == name) {
            // Deterministic preference by wanted order.
            if let Some(priority) = wanted
                .iter()
                .position(|candidate| candidate.to_ascii_lowercase() == name)
            {
                if found.is_none() {
                    found = Some(path);
                } else if let Some(existing) = &found {
                    let existing_name = existing
                        .file_name()
                        .map(|n| n.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default();
                    let existing_priority = wanted
                        .iter()
                        .position(|candidate| candidate.to_ascii_lowercase() == existing_name)
                        .unwrap_or(usize::MAX);
                    if priority < existing_priority {
                        found = Some(path);
                    }
                }
            }
        }
    }
    found
}

fn find_sidecar_with_extensions(audio_path: &Path, extensions: &[&str]) -> Option<PathBuf> {
    let stem = audio_path.file_stem()?.to_string_lossy();
    let dir = audio_path.parent()?;
    let mut best: Option<(usize, PathBuf)> = None;
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(entry_stem) = path.file_stem().map(|s| s.to_string_lossy()) else {
            continue;
        };
        if !entry_stem.eq_ignore_ascii_case(&stem) {
            continue;
        }
        let Some(ext) = path.extension().map(|s| s.to_string_lossy().to_ascii_lowercase()) else {
            continue;
        };
        let Some(priority) = extensions.iter().position(|candidate| *candidate == ext) else {
            continue;
        };
        if best.as_ref().is_none_or(|(best_priority, _)| priority < *best_priority) {
            best = Some((priority, path));
        }
    }
    best.map(|(_, path)| path)
}

/// Convenience helper used by the scanner: load sidecar lyrics (and optional
/// translation file) if present.
pub fn load_sidecar_lyrics(audio_path: &Path) -> Result<Option<ParsedLyrics>> {
    let Some(sidecar) = find_sidecar_lyrics(audio_path) else {
        return Ok(None);
    };
    let text = read_lyrics_file(&sidecar)?;
    let mut parsed = parse_lyrics_text(&text);

    if let Some(translation_path) = find_translation_lyrics(audio_path) {
        if let Ok(translation_text) = read_lyrics_file(&translation_path) {
            let translation = parse_lyrics_text(&translation_text);
            merge_translations(&mut parsed.synced, &translation.synced);
        }
    }
    Ok(Some(parsed))
}

/// Parse lyrics and return the error type expected by callers that want a
/// `Result` for empty input checks.
pub fn ensure_non_empty(parsed: ParsedLyrics) -> Result<ParsedLyrics> {
    if parsed.is_empty() {
        Err(EngineError::Lyrics("lyrics are empty".into()))
    } else {
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_lrc_and_sorts() {
        let text = "[ti:Song]\n[ar:Artist]\n[00:12.50]Second\n[00:05.00]First\n";
        let parsed = parse_lyrics_text(text);
        assert_eq!(parsed.synced.len(), 2);
        assert_eq!(parsed.synced[0].at_ms, 5_000);
        assert_eq!(parsed.synced[0].original, "First");
        assert_eq!(parsed.synced[1].at_ms, 12_500);
        assert_eq!(parsed.synced[1].original, "Second");
        assert!(parsed.unsynced.is_none());
    }

    #[test]
    fn applies_offset_and_clamps_to_zero() {
        let text = "[offset:+500]\n[00:01.00]Line\n[00:00.20]Early\n";
        let parsed = parse_lyrics_text(text);
        assert_eq!(parsed.offset_ms, 500);
        assert_eq!(parsed.synced[0].at_ms, 700);
        assert_eq!(parsed.synced[1].at_ms, 1_500);

        let negative = "[offset:-2000]\n[00:01.00]Line\n";
        let parsed = parse_lyrics_text(negative);
        assert_eq!(parsed.synced[0].at_ms, 0);
    }

    #[test]
    fn supports_multiple_timestamps_and_fraction_widths() {
        let text = "[00:10][01:20.5]Chorus\n[00:01.234]Intro\n[00:02:05]Legacy\n";
        let parsed = parse_lyrics_text(text);
        let times: Vec<u32> = parsed.synced.iter().map(|l| l.at_ms).collect();
        assert_eq!(times, vec![1_234, 2_050, 10_000, 80_500]);
        assert_eq!(parsed.synced[2].original, "Chorus");
        assert_eq!(parsed.synced[3].original, "Chorus");
    }

    #[test]
    fn merges_duplicate_timestamp_as_translation() {
        let text = "[00:10.00]Hello world\n[00:10.00]你好世界\n[00:15.00]Goodbye\n[00:15.00]再见\n[00:15.00]Extra\n";
        let parsed = parse_lyrics_text(text);
        assert_eq!(parsed.synced.len(), 3);
        assert_eq!(parsed.synced[0].translation.as_deref(), Some("你好世界"));
        assert_eq!(parsed.synced[1].original, "Goodbye");
        assert_eq!(parsed.synced[1].translation.as_deref(), Some("再见"));
        assert_eq!(parsed.synced[2].original, "Extra");
    }

    #[test]
    fn strips_enhanced_word_timestamps() {
        let text = "[00:01.00]<00:01.00>Hello <00:01.50>world";
        let parsed = parse_lyrics_text(text);
        assert_eq!(parsed.synced[0].original, "Hello world");
    }

    #[test]
    fn plain_text_becomes_unsynced() {
        let parsed = parse_lyrics_text("  Line one\nLine two\n");
        assert!(parsed.synced.is_empty());
        assert_eq!(parsed.unsynced.as_deref(), Some("Line one\nLine two"));
    }

    #[test]
    fn merges_external_translation_by_timestamp() {
        let mut original = parse_lyrics_text("[00:01.00]One\n[00:03.00]Two\n[00:10.00]Ten\n").synced;
        let translation = parse_lyrics_text("[00:01.02]一\n[00:03.00]二\n[00:10.00]十\n").synced;
        merge_translations(&mut original, &translation);
        assert_eq!(original[0].translation.as_deref(), Some("一"));
        assert_eq!(original[1].translation.as_deref(), Some("二"));
        assert_eq!(original[2].translation.as_deref(), Some("十"));
    }

    #[test]
    fn consumes_each_translation_line_at_most_once() {
        let mut original = parse_lyrics_text("[00:01.00]One\n[00:01.10]Two\n").synced;
        let translation = parse_lyrics_text("[00:01.00]一\n").synced;
        merge_translations(&mut original, &translation);
        assert_eq!(original[0].translation.as_deref(), Some("一"));
        assert!(original[1].translation.is_none());
    }

    #[test]
    fn extreme_timestamps_and_offsets_never_overflow() {
        let huge = parse_lyrics_text(
            "[offset:9223372036854775807]\n[100000000000:00]Huge\n[00:01.00]Line\n",
        );
        assert_eq!(huge.synced.len(), 1);
        assert_eq!(huge.synced[0].at_ms, u32::MAX);

        let negative = parse_lyrics_text(
            "[offset:-9223372036854775808]\n[100000000000:00]Low\n",
        );
        assert_eq!(negative.synced[0].at_ms, 0);
    }

    #[test]
    fn decodes_utf_bom_and_gb18030() {
        let utf8_bom = [0xEF, 0xBB, 0xBF, b'[', b'0', b'0', b':', b'0', b'1', b']', b'x'];
        assert_eq!(decode_lyrics_bytes(&utf8_bom), "[00:01]x");

        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("[00:01]x".encode_utf16().flat_map(|u| u.to_le_bytes()))
            .collect();
        assert_eq!(decode_lyrics_bytes(&utf16), "[00:01]x");

        // "歌词" in GBK/GB18030: B8 E8 B4 CA
        let gbk = [0xB8, 0xE8, 0xB4, 0xCA];
        assert_eq!(decode_lyrics_bytes(&gbk), "歌词");
    }

    #[test]
    fn finds_sidecar_case_insensitively() {
        let dir = std::env::temp_dir().join(format!(
            "x_music_lyrics_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("Song.flac");
        fs::write(&audio, b"fake").unwrap();
        fs::write(dir.join("SONG.LRC"), "[00:01]hi").unwrap();
        let found = find_sidecar_lyrics(&audio).unwrap();
        assert_eq!(
            found.file_name().unwrap().to_string_lossy().to_ascii_lowercase(),
            "song.lrc"
        );
        fs::remove_dir_all(&dir).ok();
    }
}
