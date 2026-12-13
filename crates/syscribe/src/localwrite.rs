//! The local write target of the CLI writers (ADR-SYS-OVERLAY-001 point 6, REQ-TRS-OVERLAY-008).
//!
//! An element of an `importedFrom:` package is a read-only base file; every command that writes one of its
//! local fields writes the element's overlay instead, creating it (with `baseHash`) when there is none. A
//! writer takes [`view`] of the element it resolved — the element itself for a native one, a copy whose
//! `file_path` is the overlay for an imported one — reads it with `syscribe_model::overlay::read_for_edit` and
//! writes it as it would any element file. Everything here is a no-op for a native element.

use std::borrow::Cow;
use std::path::Path;

use syscribe_model::element::RawElement;
use syscribe_model::overlay;

/// `elem` as a writer of local fields sees it (see the module doc). Exits 1 when the element is imported but can
/// carry no overlay (a type other than Requirement or Package).
pub fn view<'a>(model_root: &Path, elem: &'a RawElement) -> Cow<'a, RawElement> {
    match overlay::write_view(elem, model_root) {
        Ok(v) => v,
        Err(m) => {
            eprintln!("{m}");
            std::process::exit(1);
        }
    }
}

/// Exit 1 with the refusal when `field` is a source-owned field of an imported element.
pub fn refuse_source_owned(elem: &RawElement, field: &str) {
    if let Some(m) = overlay::source_owned_refusal(elem, field) {
        eprintln!("{m}");
        std::process::exit(1);
    }
}

/// Before writing `path`: create its directory when the write creates a new overlay in a new directory.
pub fn ensure_parent(path: &Path) {
    let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty() && !p.is_dir()) else { return };
    if let Err(e) = syscribe_model::fsio::create_dir_all(parent) {
        eprintln!("Cannot create {}: {e}", parent.display());
        std::process::exit(1);
    }
}

/// After writing the local write target of an imported element: name the file written.
pub fn report(elem: &RawElement) {
    if elem.imported.is_some() {
        crate::say!("{} {}", syscribe_model::fsio::wrote(), elem.file_path);
    }
}
