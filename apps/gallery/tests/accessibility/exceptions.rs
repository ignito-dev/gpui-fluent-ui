//! `exceptions.txt`: the findings the audit expects, each with its reason.
//!
//! One finding per line:
//!
//! ```text
//! <page> <rule> <node>  # why it is there
//! ```
//!
//! `<page>` is a page's slug, `<rule>` a rule's name as a failure prints it,
//! and `<node>` the node's key, `<Role>@<element id>`, also as printed. `*` in
//! any of the three matches any run of characters. The reason after `#` is
//! required. The list is exact both ways: a finding no line names fails the
//! test, and so does a line that names no finding on a run that audited
//! every page the line can name.
//!
//! One rule's lines are also read by the walk before it has a finding:
//! `keyboard.exit` names a control that keeps Tab for itself and is left
//! with Escape and then Tab. Where Tab stayed on such a stop the walk
//! presses those two keys, and the stop is reported as `keyboard.exit` if
//! they moved the focus on and as `keyboard.trap` if they did not.

use crate::rules::Violation;

/// One line of the file.
#[derive(Debug)]
pub struct Exception {
    pub line: usize,
    pub page: String,
    pub rule: String,
    pub node: String,
    pub text: String,
}

impl Exception {
    pub fn matches(&self, page: &str, violation: &Violation) -> bool {
        glob(&self.page, page)
            && glob(&self.rule, violation.rule)
            && glob(&self.node, &violation.key)
    }

    /// Whether a run that audited `pages` for the rules starting with one of
    /// `prefixes` should have met this line.
    pub fn applies_to(&self, pages: &[&str], prefixes: &[&str]) -> bool {
        pages.iter().any(|page| glob(&self.page, page))
            && prefixes
                .iter()
                .any(|prefix| self.rule.starts_with(prefix) || self.rule == "*")
    }

    /// Whether a run that audited `pages` out of `every_page` audited every
    /// page this line can name, so that the line meeting nothing means it is
    /// stale. A run limited with `A11Y_PAGES` leaves out pages a `*` line
    /// may be there for.
    pub fn covered_by(&self, pages: &[&str], every_page: &[&str]) -> bool {
        every_page
            .iter()
            .filter(|page| glob(&self.page, page))
            .all(|page| pages.contains(page))
    }
}

pub fn load() -> Vec<Exception> {
    let text = include_str!("exceptions.txt");
    let mut out = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (finding, reason) = line.split_once('#').unwrap_or_else(|| {
            panic!(
                "exceptions.txt:{}: a line needs its reason after `#`",
                index + 1
            )
        });
        assert!(
            !reason.trim().is_empty(),
            "exceptions.txt:{}: the reason after `#` is empty",
            index + 1
        );
        let fields: Vec<&str> = finding.split_whitespace().collect();
        let [page, rule, node] = fields[..] else {
            panic!(
                "exceptions.txt:{}: expected `<page> <rule> <node>  # reason`, found {line:?}",
                index + 1
            );
        };
        out.push(Exception {
            line: index + 1,
            page: page.into(),
            rule: rule.into(),
            node: node.into(),
            text: line.into(),
        });
    }
    out
}

/// `*` matches any run of characters, including none.
fn glob(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == text;
    }
    let mut rest = text;
    for (index, part) in parts.iter().enumerate() {
        if index == 0 {
            match rest.strip_prefix(part) {
                Some(after) => rest = after,
                None => return false,
            }
        } else if index == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            match rest.find(part) {
                Some(at) => rest = &rest[at + part.len()..],
                None => return false,
            }
        }
    }
    true
}
