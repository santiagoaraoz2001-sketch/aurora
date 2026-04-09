//! Line-level colorization hot path.
//!
//! `colorize_line` takes a single line of text, applies the compiled rule set,
//! resolves overlaps by priority, and writes the styled bytes into a caller-
//! provided output buffer. No allocation in the no-match path; one small
//! `Vec<Span>` in the match path.

use crate::rules::RuleSet;
use crate::theme::{Role, Theme, SGR_RESET};

/// One styled span within the line. `start`/`end` are byte offsets into the
/// original line. Spans never straddle non-ASCII chars because they are derived
/// from `regex::Match` which respects UTF-8 boundaries.
#[derive(Copy, Clone, Debug)]
struct Span {
    start: usize,
    end: usize,
    role: Role,
    priority: i32,
}

/// Colorize one line and append the result (raw bytes including SGR codes) to
/// `out`. The line should NOT include a trailing newline; the caller emits the
/// newline separately as part of `execute(b'\n')`.
///
/// On the no-match fast path this is a single `extend_from_slice`. On the
/// match path it's O(line_len * rules_hit) with the priority resolution being
/// O(spans^2) but spans is typically <5.
pub fn colorize_line(line: &str, rules: &RuleSet, theme: &Theme, out: &mut Vec<u8>) {
    // Phase 1 fast-path bypass: if the line is empty, just write nothing.
    if line.is_empty() {
        return;
    }

    // 1) Multi-pattern fast path. RegexSet returns indices of patterns that
    //    matched anywhere in the line. Linear in line length.
    let hits = rules.set.matches(line);
    if !hits.matched_any() {
        out.extend_from_slice(line.as_bytes());
        return;
    }

    // 2) Collect all spans from matching patterns.
    let mut spans: Vec<Span> = Vec::with_capacity(8);
    for idx in hits.iter() {
        let rule = rules.rules[idx];
        let re = &rules.compiled[idx];
        if rule.groups.is_empty() {
            for m in re.find_iter(line) {
                spans.push(Span {
                    start: m.start(),
                    end: m.end(),
                    role: rule.role,
                    priority: rule.priority,
                });
            }
        } else {
            for caps in re.captures_iter(line) {
                for &(gi, role) in rule.groups {
                    if let Some(m) = caps.get(gi) {
                        spans.push(Span {
                            start: m.start(),
                            end: m.end(),
                            role,
                            priority: rule.priority,
                        });
                    }
                }
            }
        }
    }

    if spans.is_empty() {
        out.extend_from_slice(line.as_bytes());
        return;
    }

    // 3) Resolve overlaps. Sort by (start ASC, priority DESC, end ASC) so the
    //    highest-priority span at any starting position is considered first.
    //    Walk forward keeping a cursor; drop spans that overlap an already-
    //    placed higher-priority span.
    spans.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then(b.priority.cmp(&a.priority))
            .then(a.end.cmp(&b.end))
    });

    let mut kept: Vec<Span> = Vec::with_capacity(spans.len());
    let mut cursor = 0usize;
    for s in spans {
        if s.start >= cursor && s.end > s.start {
            cursor = s.end;
            kept.push(s);
        }
    }

    // 4) Emit: literal bytes between spans, SGR-wrapped bytes for spans.
    let bytes = line.as_bytes();
    let mut i = 0usize;
    for s in &kept {
        if s.start > i {
            out.extend_from_slice(&bytes[i..s.start]);
        }
        theme.style_for(s.role).open(out);
        out.extend_from_slice(&bytes[s.start..s.end]);
        out.extend_from_slice(SGR_RESET);
        i = s.end;
    }
    if i < bytes.len() {
        out.extend_from_slice(&bytes[i..]);
    }
}

/// Returns true if any rule whose role is `Error` matches anywhere in the line.
/// Cheap — only used to gate the first-error flash in `parser.rs` (Phase 2).
pub fn line_has_error(line: &str, rules: &RuleSet) -> bool {
    let hits = rules.set.matches(line);
    if !hits.matched_any() {
        return false;
    }
    hits.iter()
        .any(|idx| matches!(rules.rules[idx].role, Role::Error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tokyo_night;

    fn rs() -> RuleSet {
        RuleSet::for_command("test")
    }

    fn colorize(line: &str) -> String {
        let mut out = Vec::new();
        colorize_line(line, &rs(), &tokyo_night(), &mut out);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn no_match_passes_through() {
        assert_eq!(colorize("just some text"), "just some text");
    }

    #[test]
    fn empty_line_is_empty() {
        assert_eq!(colorize(""), "");
    }

    #[test]
    fn url_gets_colored() {
        let s = colorize("see https://example.com here");
        assert!(s.contains("\x1b["));
        assert!(s.contains("https://example.com"));
        assert!(s.contains(
            SGR_RESET
                .iter()
                .map(|&b| b as char)
                .collect::<String>()
                .as_str()
        ));
    }

    #[test]
    fn error_keyword_is_colored() {
        let s = colorize("error: something failed");
        assert!(s.contains("\x1b["));
    }

    #[test]
    fn line_has_error_detects_error_keyword() {
        let r = rs();
        assert!(line_has_error("error: boom", &r));
        assert!(!line_has_error("all good", &r));
    }

    #[test]
    fn priority_resolution_no_overlap_corruption() {
        // "error: 1.2s https://x.com" — three different rules, no overlap.
        let s = colorize("error: 1.2s https://x.com");
        // Just ensure it didn't truncate or duplicate content.
        assert!(s.contains("error"));
        assert!(s.contains("1.2s"));
        assert!(s.contains("https://x.com"));
    }
}
