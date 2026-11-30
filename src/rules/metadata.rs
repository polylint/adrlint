//! The metadata rules, `MADR21` and `ADR53`.
//!
//! `MADR21` is a port of madrlint's `Rule21`: the YAML front matter must parse. The document model
//! already carries the parser's verdict, so this rule only turns it into a finding. `ADR53` requires a
//! numbered ADR to carry a front matter block with a `status`, because `adrlint lock` reads the status
//! from it.

use std::path::Path;

use crate::adr::Document;
use crate::diagnostics::Diagnostic;
use crate::discovery;
use crate::lock;

/// Why a numbered ADR's front matter cannot carry its status.
pub const MISSING_FRONT_MATTER: &str =
    "missing YAML front matter: a numbered ADR must open with a `---` block on line 1 that sets `status`";

/// The `ADR53` message for a block that parses but names no status.
pub const MISSING_STATUS: &str = "YAML front matter has no `status`";

/// The message for a block that does not parse; `MADR21` carries the parser's own wording.
pub const INVALID_FRONT_MATTER: &str = "YAML front matter does not parse";

/// Why `document` has no usable status, or `None` when it has one.
pub fn status_problem(document: &Document) -> Option<&'static str> {
    let Some(front_matter) = document.front_matter.as_ref() else {
        return Some(MISSING_FRONT_MATTER);
    };
    if front_matter.error.is_some() {
        return Some(INVALID_FRONT_MATTER);
    }
    lock::status(document).trim().is_empty().then_some(MISSING_STATUS)
}

/// Reports the front matter's YAML error (`MADR21`) and, for a numbered ADR, a missing block or
/// `status` (`ADR53`).
///
/// Unlike madrlint, the parser's message is reported verbatim rather than capitalised: a linter
/// does not rewrite the diagnostics it relays.
pub fn check_metadata(document: &Document, path: &Path) -> Vec<Diagnostic> {
    if let Some(error) = document
        .front_matter
        .as_ref()
        .and_then(|front_matter| front_matter.error.as_ref())
    {
        return vec![Diagnostic::error(
            "MADR21",
            path,
            error.line,
            format!("YAML front matter: {}", error.message.trim()),
        )];
    }

    let numbered = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(discovery::is_numbered);
    match status_problem(document).filter(|_| numbered) {
        Some(message) => vec![Diagnostic::error("ADR53", path, 1, message)],
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adr::parse;

    #[test]
    fn should_report_a_yaml_error_on_its_file_line() {
        let source = "---\ntitle: ok\n  bad: indent\n---\n\n# Title\n";
        let diagnostics = check_metadata(&parse(source), Path::new("docs/adr/0001-test.md"));

        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.code, "MADR21");
        assert_eq!(diagnostic.line, 3);
        assert!(diagnostic.message.starts_with("YAML front matter: "));
    }

    #[test]
    fn should_accept_valid_front_matter() {
        let source = "---\nstatus: accepted\n---\n# Title\n";
        assert!(check_metadata(&parse(source), Path::new("docs/adr/0001-test.md")).is_empty());
    }

    #[test]
    fn should_not_require_front_matter_of_an_unnumbered_file() {
        assert!(check_metadata(&parse("# Title\n"), Path::new("docs/adr/notes.md")).is_empty());
    }

    #[test]
    fn should_report_adr53_when_a_numbered_adr_has_no_usable_status() {
        let cases = [
            ("no block", "# Title\n", MISSING_FRONT_MATTER),
            (
                "thematic break instead of the fence",
                "***\n\nstatus: accepted\ndate: 2026-11-30\n\n# Title\n",
                MISSING_FRONT_MATTER,
            ),
            (
                "unclosed block",
                "---\nstatus: accepted\n\n# Title\n",
                MISSING_FRONT_MATTER,
            ),
            (
                "block after line 1",
                "\n---\nstatus: accepted\n---\n# Title\n",
                MISSING_FRONT_MATTER,
            ),
            ("empty block", "---\n---\n# Title\n", MISSING_STATUS),
            ("no status key", "---\ndate: 2026-11-30\n---\n# Title\n", MISSING_STATUS),
            ("null status", "---\nstatus:\n---\n# Title\n", MISSING_STATUS),
            ("blank status", "---\nstatus: \" \"\n---\n# Title\n", MISSING_STATUS),
        ];
        for (name, source, message) in cases {
            let diagnostics = check_metadata(&parse(source), Path::new("docs/adr/0002-broken.md"));
            assert_eq!(diagnostics.len(), 1, "{name}: {diagnostics:?}");
            assert_eq!(diagnostics[0].code, "ADR53", "{name}");
            assert_eq!(diagnostics[0].line, 1, "{name}");
            assert_eq!(diagnostics[0].message, message, "{name}");
        }
    }
}
