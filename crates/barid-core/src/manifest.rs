//! The offer manifest and its canonical hash.
//!
//! The manifest is the list of files a transfer will carry, with each file's
//! size and SHA-256. Its hash is the session's identity: resume matches on it,
//! and a changed manifest is a new session rather than a continuation
//! (`chunking-and-resumption.md`, ADR-009).
//!
//! `message-formats.md` defines the canonical form as "JSON with sorted keys, no
//! whitespace, UTF-8" and the hash as SHA-256 over the canonical `files` array.
//! [`Manifest::canonical_json`] produces exactly that, and a test pins the bytes.

use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::integrity::{Digest, DIGEST_LEN};

/// One file in an offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// Sender-chosen identifier, unique within the manifest.
    pub id: String,
    /// Display name, no path.
    pub name: String,
    /// Path relative to the destination root.
    pub rel_path: String,
    /// Size in bytes.
    pub size: u64,
    /// Media type, advisory.
    pub mime: String,
    /// SHA-256 over the whole file.
    pub sha256: Digest,
}

impl FileEntry {
    /// Builds an entry, checking the id is usable and the hash parses.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        rel_path: impl Into<String>,
        size: u64,
        mime: impl Into<String>,
        sha256_hex: &str,
    ) -> Result<Self> {
        let id = id.into();
        if id.is_empty() {
            return Err(Error::OutOfRange {
                what: "empty file id",
            });
        }
        Ok(FileEntry {
            id,
            name: name.into(),
            rel_path: rel_path.into(),
            size,
            mime: mime.into(),
            sha256: Digest::from_hex(sha256_hex)?,
        })
    }
}

/// The complete list of files in one offer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manifest {
    files: Vec<FileEntry>,
}

impl Manifest {
    /// Builds a manifest, rejecting duplicate or empty file ids.
    pub fn new(files: Vec<FileEntry>) -> Result<Self> {
        for (index, file) in files.iter().enumerate() {
            if file.id.is_empty() {
                return Err(Error::OutOfRange {
                    what: "empty file id",
                });
            }
            if files[..index].iter().any(|other| other.id == file.id) {
                return Err(Error::OutOfRange {
                    what: "duplicate file id",
                });
            }
        }
        Ok(Manifest { files })
    }

    /// The files, in the order the manifest lists them.
    #[must_use]
    pub fn files(&self) -> &[FileEntry] {
        &self.files
    }

    /// How many files the manifest holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether the manifest holds no files, as in a text-only share.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The sum of every file's size.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// The file at a manifest index, which is what `fileIndex` on the wire means.
    #[must_use]
    pub fn file(&self, index: usize) -> Option<&FileEntry> {
        self.files.get(index)
    }

    /// The manifest index of a file id.
    #[must_use]
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.files.iter().position(|file| file.id == id)
    }

    /// The canonical `files` array: keys sorted, no whitespace, UTF-8.
    #[must_use]
    pub fn canonical_json(&self) -> String {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|file| {
                let mut object = Map::new();
                object.insert("id".to_string(), Value::String(file.id.clone()));
                object.insert("mime".to_string(), Value::String(file.mime.clone()));
                object.insert("name".to_string(), Value::String(file.name.clone()));
                object.insert("relPath".to_string(), Value::String(file.rel_path.clone()));
                object.insert("sha256".to_string(), Value::String(file.sha256.to_hex()));
                object.insert("size".to_string(), Value::from(file.size));
                Value::Object(object)
            })
            .collect();
        // serde_json's map is ordered by key and its compact form adds no
        // whitespace, which is exactly the canonical form the documents describe.
        Value::Array(files).to_string()
    }

    /// The manifest hash: SHA-256 over [`Manifest::canonical_json`].
    #[must_use]
    pub fn hash(&self) -> Digest {
        Digest::of(self.canonical_json().as_bytes())
    }

    /// The manifest hash as lowercase hex, the form that appears on the wire.
    #[must_use]
    pub fn hash_hex(&self) -> String {
        self.hash().to_hex()
    }
}

/// Checks that a string is a well-formed lowercase or uppercase SHA-256 digest.
pub fn is_sha256_hex(text: &str) -> bool {
    text.len() == DIGEST_LEN * 2 && Digest::from_hex(text).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const HASH_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn entry(id: &str, size: u64, hash: &str) -> FileEntry {
        FileEntry::new(
            id,
            "report.pdf",
            "docs/report.pdf",
            size,
            "application/pdf",
            hash,
        )
        .expect("valid entry")
    }

    #[test]
    fn the_canonical_form_is_sorted_and_has_no_whitespace() {
        let manifest = Manifest::new(vec![entry("f1", 1048576, HASH_A)]).expect("valid");
        let canonical = manifest.canonical_json();
        assert_eq!(
            canonical,
            format!(
                r#"[{{"id":"f1","mime":"application/pdf","name":"report.pdf","relPath":"docs/report.pdf","sha256":"{HASH_A}","size":1048576}}]"#
            )
        );
        assert!(!canonical.contains(' '));
        assert!(!canonical.contains('\n'));
    }

    #[test]
    fn the_hash_is_stable_and_order_sensitive() {
        let a = entry("f1", 1, HASH_A);
        let b = entry("f2", 2, HASH_B);
        let forward = Manifest::new(vec![a.clone(), b.clone()]).expect("valid");
        let backward = Manifest::new(vec![b, a]).expect("valid");
        assert_eq!(forward.hash(), forward.hash());
        assert_eq!(forward.hash_hex().len(), 64);
        assert_ne!(forward.hash(), backward.hash());
    }

    #[test]
    fn a_changed_file_changes_the_manifest_hash() {
        let before = Manifest::new(vec![entry("f1", 10, HASH_A)]).expect("valid");
        let after = Manifest::new(vec![entry("f1", 11, HASH_A)]).expect("valid");
        assert_ne!(before.hash(), after.hash());
    }

    #[test]
    fn duplicate_and_empty_ids_are_rejected() {
        assert!(Manifest::new(vec![entry("f1", 1, HASH_A), entry("f1", 2, HASH_B)]).is_err());
        assert!(FileEntry::new("", "n", "p", 1, "m", HASH_A).is_err());
    }

    #[test]
    fn an_index_maps_to_the_file_the_wire_calls_file_index() {
        let manifest =
            Manifest::new(vec![entry("f1", 1, HASH_A), entry("f2", 2, HASH_B)]).expect("valid");
        assert_eq!(manifest.file(1).expect("present").id, "f2");
        assert_eq!(manifest.index_of("f2"), Some(1));
        assert_eq!(manifest.index_of("nope"), None);
        assert_eq!(manifest.file(2), None);
        assert_eq!(manifest.total_bytes(), 3);
    }

    #[test]
    fn a_text_only_share_has_an_empty_manifest() {
        let manifest = Manifest::new(vec![]).expect("valid");
        assert!(manifest.is_empty());
        assert_eq!(manifest.canonical_json(), "[]");
    }

    #[test]
    fn sha256_hex_is_checked() {
        assert!(is_sha256_hex(HASH_A));
        assert!(!is_sha256_hex("abc"));
        assert!(!is_sha256_hex(&HASH_A[..63]));
    }
}
