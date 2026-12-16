//! The report of a run, in `target/fluent-snapshot/`:
//!
//! - `report.md` and `report.json`: the counts for every component and theme
//!   that ran, and every mismatch. This is the file to open first, and it
//!   stays readable however many components there are.
//! - `reports/<id>.md` and `reports/<id>.json`: one component in full, with
//!   every check that passed inside a tolerance.
//! - `mismatches/<theme>/<case>.png`: an image for each mismatching case.
//!
//! Cases run on several threads, so each adds its result to what the process
//! has so far, and the report is written once, when the run is over. It
//! holds the cases that ran: with a filter, that is the filtered ones, and a
//! component the filter left out keeps the file an earlier run wrote for it.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Mutex;

use fluent_gallery::pages;
use fluent_snapshot::reference::{THEMES, theme_slug};
use fluent_snapshot::{output_dir, write_side_by_side};
use gpui_fluent_ui::theme::FluentAppearance;
use image::RgbaImage;
use serde_json::{Value, json};

use crate::checks::CaseResult;
use crate::known::Known;

/// One case's result, and where it belongs in the report.
struct Entry {
    theme: FluentAppearance,
    page: &'static str,
    /// The case's place in its page's table.
    index: usize,
    result: CaseResult,
}

static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// Adds one case's result to the run.
pub fn record(theme: FluentAppearance, page: &'static str, index: usize, result: CaseResult) {
    ENTRIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(Entry {
            theme,
            page,
            index,
            result,
        });
}

/// The results of one theme and page.
struct Group<'a> {
    theme: FluentAppearance,
    page: &'static str,
    results: Vec<&'a CaseResult>,
    /// The whole list of known differences.
    known: &'a [Known],
}

impl Group<'_> {
    fn is_known(&self, case: &str, property: &str) -> Option<&Known> {
        let theme = theme_slug(self.theme);
        self.known
            .iter()
            .find(|entry| entry.theme == theme && entry.case == case && entry.property == property)
    }

    fn matching(&self) -> usize {
        self.results
            .iter()
            .filter(|result| result.is_match())
            .count()
    }

    fn checks(&self) -> usize {
        self.results.iter().map(|result| result.checks.len()).sum()
    }

    fn png_checks(&self) -> usize {
        self.results
            .iter()
            .flat_map(|result| &result.checks)
            .filter(|check| check.png)
            .count()
    }

    fn png_skipped(&self) -> usize {
        self.results.iter().map(|result| result.skipped.len()).sum()
    }

    fn mismatches(&self) -> usize {
        self.results
            .iter()
            .map(|result| result.mismatches().count())
            .sum()
    }

    /// The checks that passed inside a tolerance: case, property, note.
    fn notes(&self) -> Vec<(&str, &str, &str)> {
        self.results
            .iter()
            .flat_map(|result| {
                result.checks.iter().filter_map(|check| {
                    Some((
                        result.case.as_str(),
                        check.property.as_str(),
                        check.note.as_deref()?,
                    ))
                })
            })
            .collect()
    }

    /// The row of counts the tables show.
    fn counts(&self) -> [usize; 6] {
        [
            self.results.len(),
            self.matching(),
            self.mismatches(),
            self.checks(),
            self.png_checks(),
            self.png_skipped(),
        ]
    }
}

/// Where a case's mismatch image goes, relative to the report.
fn image_name(theme: FluentAppearance, case: &str) -> String {
    format!(
        "mismatches/{}/{}.png",
        theme_slug(theme),
        case.replace('/', "__")
    )
}

/// Removes the image a previous run left for a case, so the directory only
/// ever shows the cases that mismatch now.
pub fn clear_image(theme: FluentAppearance, case: &str) {
    let _ = std::fs::remove_file(output_dir().join(image_name(theme, case)));
}

/// Writes the image of a mismatching case: the capture beside the reference
/// PNG and a map of where they differ, or the capture alone where there is no
/// PNG. Returns the image's path relative to the report.
pub fn write_image(
    theme: FluentAppearance,
    case: &str,
    actual: &RgbaImage,
    expected: Option<&RgbaImage>,
) -> Option<String> {
    let name = image_name(theme, case);
    let path: PathBuf = output_dir().join(&name);
    let written = match expected {
        Some(expected) => write_side_by_side(actual, expected, 4, &path).is_ok(),
        None => {
            path.parent()
                .is_some_and(|directory| std::fs::create_dir_all(directory).is_ok())
                && actual.save(&path).is_ok()
        }
    };
    written.then_some(name)
}

/// Writes the report of everything recorded, and returns where the summary
/// is. Nothing is written when no case ran.
pub fn write(known: &[Known]) -> Option<PathBuf> {
    let mut entries = ENTRIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if entries.is_empty() {
        return None;
    }
    entries.sort_by_key(|entry| entry.index);
    // Component by component, in the gallery's order, each in every theme.
    let mut groups = Vec::new();
    for page in pages::ALL {
        for theme in THEMES {
            let results: Vec<&CaseResult> = entries
                .iter()
                .filter(|entry| entry.theme == theme && entry.page == page.slug)
                .map(|entry| &entry.result)
                .collect();
            if !results.is_empty() {
                groups.push(Group {
                    theme,
                    page: page.slug,
                    results,
                    known,
                });
            }
        }
    }

    let directory = output_dir();
    let reports = directory.join("reports");
    // Only what this invocation ran: a component's report from an earlier
    // run would read as if it were this one's.
    let _ = std::fs::remove_dir_all(&reports);
    std::fs::create_dir_all(&reports).ok()?;
    for page in pages::ALL {
        let own: Vec<&Group<'_>> = groups
            .iter()
            .filter(|group| group.page == page.slug)
            .collect();
        if own.is_empty() {
            continue;
        }
        std::fs::write(
            reports.join(format!("{}.md", page.slug)),
            component_markdown(page.slug, page.label, &own),
        )
        .ok()?;
        std::fs::write(
            reports.join(format!("{}.json", page.slug)),
            serde_json::to_string_pretty(&json_report(&own, true)).unwrap_or_default(),
        )
        .ok()?;
    }

    let all: Vec<&Group<'_>> = groups.iter().collect();
    let path = directory.join("report.md");
    std::fs::write(&path, summary_markdown(&all)).ok()?;
    std::fs::write(
        directory.join("report.json"),
        serde_json::to_string_pretty(&json_report(&all, false)).unwrap_or_default(),
    )
    .ok()?;
    Some(path)
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// The table of counts, one row per group and a row of totals. Returns the
/// totals.
fn counts_table(out: &mut String, groups: &[&Group<'_>], link: bool) -> [usize; 6] {
    out.push_str(
        "| Component | Theme | Cases | Matching | Mismatches | Checks | From the PNG | Skipped: no reference PNG |\n\
         |---|---|---:|---:|---:|---:|---:|---:|\n",
    );
    let mut totals = [0usize; 6];
    for group in groups {
        let row = group.counts();
        for (total, value) in totals.iter_mut().zip(row) {
            *total += value;
        }
        let component = if link {
            format!("[{0}](reports/{0}.md)", group.page)
        } else {
            group.page.to_string()
        };
        let _ = writeln!(
            out,
            "| {component} | {} | {} | {} | {} | {} | {} | {} |",
            theme_slug(group.theme),
            row[0],
            row[1],
            row[2],
            row[3],
            row[4],
            row[5]
        );
    }
    let _ = writeln!(
        out,
        "| **all** | | **{}** | **{}** | **{}** | **{}** | **{}** | **{}** |",
        totals[0], totals[1], totals[2], totals[3], totals[4], totals[5]
    );
    out.push_str(
        "\n*From the PNG* counts the checks whose expectation is read from a reference PNG \
         rather than the manifest: where a text's ink is, and a placeholder's colour. \
         `reference/captures/` is not checked in; where it is absent those checks are counted \
         under *Skipped* and nothing else changes.\n",
    );
    totals
}

/// The mismatches of `groups`, a table per group that has any. `images` is
/// where the mismatch images are, relative to the file being written.
fn mismatch_tables(out: &mut String, groups: &[&Group<'_>], images: &str) {
    if groups.iter().all(|group| group.mismatches() == 0) {
        out.push_str("None.\n");
    }
    for group in groups.iter().filter(|group| group.mismatches() > 0) {
        let _ = writeln!(
            out,
            "### {} / {}\n\n| Case | Property | Expected | Actual | | Image |\n|---|---|---|---|---|---|",
            group.page,
            theme_slug(group.theme)
        );
        for result in &group.results {
            for check in result.mismatches() {
                let status = match group.is_known(&result.case, &check.property) {
                    Some(known) => format!("listed: {}", known.reason),
                    None => "**new**".to_string(),
                };
                let image = result
                    .image
                    .as_ref()
                    .map_or_else(String::new, |image| format!("[image]({images}{image})"));
                let _ = writeln!(
                    out,
                    "| `{}` | `{}` | {} | {} | {} | {} |",
                    result.case,
                    check.property,
                    cell(&check.expected),
                    cell(&check.actual),
                    cell(&status),
                    image
                );
            }
        }
        out.push('\n');
    }
}

const VERDICTS: &str = "A case matches when every check on it passed. A mismatch marked \
     *listed* is in `apps/gallery/tests/known-differences/` and does not fail the run; one \
     marked **new** does.";

const TOLERANCES: &str = "Checks that passed without being exact. Text is the reason for most \
     of them: a box whose width its text decides may be up to a pixel wider than the \
     reference's, a part placed after or around such a text moves by less than a pixel with it, \
     a part centred on a half pixel sits half a pixel to one side, the edges of a label's ink \
     may be a pixel from the reference PNG's, and the most covered pixel of a \
     text's ink may fall short of the text's colour. The tolerances and their reasons are the \
     constants at the top of `apps/gallery/tests/reference/checks.rs`.";

/// `report.md`: every component's counts and every mismatch.
fn summary_markdown(groups: &[&Group<'_>]) -> String {
    let mut out = String::new();
    out.push_str("# Reference comparison\n\n");
    let _ = writeln!(
        out,
        "Every case of every registered component, captured headlessly from the gallery's \
         specimens and compared with the measured Fluent UI React v9 reference in `reference/`. \
         Written by `cargo test -p fluent-gallery --test reference`; this file holds the cases \
         that ran in the last invocation, which is all of them unless it was given a filter. \
         Each component's link is its own report, with every check that was not exact.\n\n\
         {VERDICTS}\n"
    );

    out.push_str("## Matches\n\n");
    counts_table(&mut out, groups, true);

    out.push_str("\n## Mismatches\n\n");
    mismatch_tables(&mut out, groups, "");

    out.push_str("\n## Inside a tolerance\n\n");
    let _ = writeln!(
        out,
        "{TOLERANCES}\n\n| Component | Theme | Checks inside a tolerance |\n|---|---|---:|"
    );
    for group in groups {
        let _ = writeln!(
            out,
            "| [{0}](reports/{0}.md) | {1} | {2} |",
            group.page,
            theme_slug(group.theme),
            group.notes().len()
        );
    }
    out
}

/// `reports/<id>.md`: one component in full.
fn component_markdown(slug: &str, label: &str, groups: &[&Group<'_>]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# {label}: reference comparison\n\n\
         The cases of `{slug}` that ran in the last invocation of \
         `cargo test -p fluent-gallery --test reference`, compared with \
         `reference/{}`. The summary of the whole run is [`report.md`](../report.md).\n\n\
         {VERDICTS}\n",
        fluent_snapshot::reference::component(slug)
            .map_or("manifests/", |component| component.manifest_path())
    );

    out.push_str("## Matches\n\n");
    counts_table(&mut out, groups, false);

    out.push_str("\n## Mismatches\n\n");
    mismatch_tables(&mut out, groups, "../");

    let _ = writeln!(out, "\n## Inside a tolerance\n\n{TOLERANCES}\n");
    let mut any = false;
    for group in groups {
        let notes = group.notes();
        if notes.is_empty() {
            continue;
        }
        any = true;
        let _ = writeln!(
            out,
            "<details><summary>{}: {} checks</summary>\n\n| Case | Property | Difference |\n|---|---|---|",
            theme_slug(group.theme),
            notes.len()
        );
        for (case, property, note) in notes {
            let _ = writeln!(out, "| `{case}` | `{property}` | {} |", cell(note));
        }
        out.push_str("\n</details>\n\n");
    }
    if !any {
        out.push_str("None.\n");
    }
    out
}

/// The JSON of `groups`. `full` adds every check that passed inside a
/// tolerance; the summary gives their count.
fn json_report(groups: &[&Group<'_>], full: bool) -> Value {
    let groups: Vec<Value> = groups
        .iter()
        .map(|group| {
            let mismatches: Vec<Value> = group
                .results
                .iter()
                .flat_map(|result| {
                    result.mismatches().map(|check| {
                        let known = group.is_known(&result.case, &check.property);
                        json!({
                            "case": result.case,
                            "property": check.property,
                            "expected": check.expected,
                            "actual": check.actual,
                            "fromPng": check.png,
                            "listed": known.is_some(),
                            "reason": known.map(|known| known.reason.clone()),
                            "image": result.image,
                        })
                    })
                })
                .collect();
            let mut value = json!({
                "theme": theme_slug(group.theme),
                "component": group.page,
                "cases": group.results.len(),
                "matching": group.matching(),
                "checks": group.checks(),
                "checksFromPng": group.png_checks(),
                "skippedNoReferencePng": group.png_skipped(),
                "mismatches": mismatches,
                "withinToleranceCount": group.notes().len(),
            });
            if full {
                let within: Vec<Value> = group
                    .results
                    .iter()
                    .flat_map(|result| {
                        result.checks.iter().filter_map(|check| {
                            Some(json!({
                                "case": result.case,
                                "property": check.property,
                                "expected": check.expected,
                                "actual": check.actual,
                                "difference": check.note.as_ref()?,
                            }))
                        })
                    })
                    .collect();
                value["withinTolerance"] = Value::Array(within);
            }
            value
        })
        .collect();
    json!({
        "suite": "cargo test -p fluent-gallery --test reference",
        "groups": groups,
    })
}
