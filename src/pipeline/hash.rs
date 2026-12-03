//! Content hashing for SSOT item directories.
//!
//! The pipeline records a SHA-256 of every installed item's source
//! directory in the lockfile so that `doctor` can detect drift and
//! `update` can tell whether the source of an item changed.

use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::fs;
use std::path::Path;

use super::discovery::walk_files;

/// Lowercase hex SHA-256 of the original bytes, for legacy file records.
pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// SHA-256 of UTF-8 content with CR runs before LF removed, or of raw binary bytes.
pub(super) fn content_hash(bytes: &[u8]) -> String {
    sha256_hex(&normalized_content(bytes))
}

fn normalized_content(bytes: &[u8]) -> Cow<'_, [u8]> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        if text.contains("\r\n") {
            let mut normalized = String::with_capacity(text.len());
            for line in text.split_inclusive('\n') {
                if let Some(line) = line.strip_suffix('\n') {
                    normalized.push_str(line.trim_end_matches('\r'));
                    normalized.push('\n');
                } else {
                    normalized.push_str(line);
                }
            }
            return Cow::Owned(normalized.into_bytes());
        }
    }
    Cow::Borrowed(bytes)
}

/// Best-effort legacy SHA-256 over sorted discovered paths and readable, normalized content.
/// Recursive discovery skips symlinks and traversal errors and can include
/// non-directory special entries. A read failure retains that entry's path in the
/// digest but omits its bytes. Returns `None` when discovery yields no entries.
/// Used for `LockedItem.hash` and `doctor` drift detection.
pub(crate) fn hash_item_dir(dir: &Path) -> Option<String> {
    let mut files = walk_files(dir);
    if files.is_empty() {
        return None;
    }
    files.sort();
    let mut hasher = Sha256::new();
    for file in &files {
        let relative = file.strip_prefix(dir).unwrap_or(file);
        hasher.update(relative.to_string_lossy().as_bytes());
        if let Ok(content) = fs::read(file) {
            hasher.update(normalized_content(&content));
        }
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizing_text_twice_keeps_the_same_bytes() {
        let once = normalized_content(b"a\r\r\nb\r\n\rc\r\r");
        assert_eq!(normalized_content(&once), once);
        assert_eq!(once.as_ref(), b"a\nb\n\rc\r\r");
    }

    #[test]
    fn text_content_hash_preserves_lone_carriage_returns() {
        let crlf = content_hash(b"a\r\nb\rc\n");
        assert_eq!(crlf, sha256_hex(b"a\nb\rc\n"));
        assert_ne!(crlf, content_hash(b"a\nbc\n"));
    }
}
