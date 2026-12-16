//! The accessibility audit: every gallery page, the whole accessibility tree
//! GPUI builds for it, checked against the rules of `docs/accessibility.md`.
//!
//! Each test mounts every page the gallery has (`pages::destinations()`, so a
//! page added to `pages/registry.rs` is audited with no change here) in a
//! headless window, tells the window a screen reader has connected
//! (`VisualTestContext::simulate_accessibility_activation`, the only way GPUI
//! builds the tree), and reads back the tree GPUI would send to the platform
//! (`Window::debug_a11y_tree_json`; see `tree.rs` for what that holds and what
//! it does not).
//!
//! - `the_tree_of_every_page_follows_the_rules`: the page as the gallery
//!   window shows it, toolbar and navigation included. Names, words read
//!   twice, decorations, states, and what each container holds (`rules.rs`).
//!   Writes each page's tree as text to
//!   `target/tmp/a11y-audit/gpui/<page>.txt`, the format `tools/a11y-audit/`
//!   writes the platforms' trees in.
//! - `walk_pages_<n>_of_6`: the page alone, in one walk; each test takes a
//!   sixth of the pages, so the harness walks them in parallel. Tab from the
//!   top of the page: every stop has a node, none is disabled, and Tab never
//!   leaves the focus where it was or loses it (the `keyboard-<n>` report).
//!   One kind of control keeps Tab for itself and gives the keyboard another
//!   way out, Escape and then Tab: a code editor. Where `exceptions.txt` has
//!   a `keyboard.exit` line for the stop Tab stayed on, the walk presses
//!   those two keys instead, reports the stop as `keyboard.exit` if they
//!   moved the focus on and as a trap if they did not, and goes on.
//!   At a stop that can open something, Enter; whatever dialog, menu or list
//!   opens must hold the focus (or, for a list, its active option), and
//!   Escape must close each level in turn and put the focus back on its
//!   opener (the `overlays-<n>` report).
//!
//! A gallery page shows one control hundreds of times, and Tab does the same
//! on each, so the walk is bounded unless asked otherwise:
//!
//! - by default it presses Tab `A11Y_WALK_PRESSES` times a page (48), and
//!   opens each kind of control (a role and the first segment of an element
//!   id) once. A page with fewer stops is walked round. On a longer one the
//!   report names the kinds of control the walk did not stop on; whether Tab
//!   comes back to where it started, and which controls it never reaches,
//!   are not checked; and an exception line that matched nothing is not an
//!   error, since the walk did not get to every finding.
//! - `A11Y_WALK=full` walks round every page whatever its length and opens
//!   at every stop: it adds that Tab comes back, that nothing cycles, that
//!   every enabled control (or its composite) is reached, and that every
//!   line of `exceptions.txt` still matches something.
//!
//! A finding that cannot be fixed here is listed in `exceptions.txt` with its
//! reason; see `exceptions.rs` for the format.
//!
//! Each key lays out and paints the whole page, which at opt-level 0 is
//! minutes a page. Run the audit with the `audit` profile (optimised, debug
//! assertions on; see the root `Cargo.toml`):
//!
//! ```text
//! cargo test --profile audit -p fluent-gallery --test accessibility
//! A11Y_PAGES=menu,dialog cargo test --profile audit -p fluent-gallery --test accessibility
//! A11Y_WALK=full cargo test --profile audit -p fluent-gallery --test accessibility -- walk_pages
//! cargo test --profile audit -p fluent-gallery --test accessibility -- --nocapture --test-threads 3
//! ```
//!
//! Where each test is, a line a page, is on stderr (`--nocapture`) and in
//! `target/tmp/a11y-audit/progress.log` while it runs; the reports and each
//! page's tree are beside it.
//!
//! It reads the provenance GPUI records only with debug assertions on, so it
//! refuses to run without them.

mod exceptions;
mod rules;
mod tree;

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;

use fluent_gallery::brand::Brand;
use fluent_gallery::pages::{self, Page};
use fluent_gallery::shell::Gallery;
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::{
    AnyView, AnyWindowHandle, App, AppContext as _, FocusHandle, Pixels, Size, TestAppContext,
    VisualTestContext, Window, px, size,
};

use crate::exceptions::Exception;
use crate::rules::{COMPOSITES, INTERACTIVE, Violation};
use crate::tree::{Node, Tree};

/// The gallery window's own size (`apps/gallery/src/lib.rs`).
const VIEWPORT: Size<Pixels> = size(px(1440.), px(960.));

/// The rules each test owns, by the prefix of their names: an exception line
/// for another test's rule is not this test's to find.
const TREE_RULES: &[&str] = &[
    "name.",
    "role.",
    "decoration",
    "state.",
    "structure.",
    "text.",
];
const KEYBOARD_RULES: &[&str] = &["keyboard."];
const OVERLAY_RULES: &[&str] = &["overlay."];

/// Gallery card chrome buttons (disclosing collapsed specimen rows or code
/// excerpts) are in-page gallery controls, not component overlay triggers.
const GALLERY_DISCLOSURE_IDS: &[&str] = &["show-all-states", "toggle-code", "copy-code"];

/// Roles whose activation may open something.
const OPENERS: &[&str] = &["Button", "ComboBox", "EditableComboBox", "MenuItem"];

/// Roles of what an opener opens.
const OVERLAYS: &[&str] = &["Dialog", "AlertDialog", "Menu", "ListBox"];

/// The pages to audit: every page, or the ones `A11Y_PAGES` names.
fn selected_pages() -> Vec<&'static Page> {
    // Not `assert!`: a release build of the tests must still compile, and
    // say this when it is run.
    if !cfg!(debug_assertions) {
        panic!("the audit reads the element ids GPUI records in debug builds only");
    }
    let all: Vec<&'static Page> = pages::destinations().collect();
    match std::env::var("A11Y_PAGES") {
        Ok(list) if !list.trim().is_empty() => {
            let wanted: Vec<&str> = list.split(',').map(str::trim).collect();
            for slug in &wanted {
                assert!(
                    all.iter().any(|page| page.slug == *slug),
                    "A11Y_PAGES names `{slug}`, which is not a page"
                );
            }
            all.into_iter()
                .filter(|page| wanted.contains(&page.slug))
                .collect()
        }
        _ => all,
    }
}

/// Where the trees are written.
fn output_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a11y-audit")
}

/// Says where a test is, on stderr (shown with `--nocapture`) and as a line
/// of `target/tmp/a11y-audit/progress.log`, which can be read while the
/// tests run.
fn progress(line: &str) {
    use std::io::Write as _;
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0)
        % 86_400;
    let line = format!(
        "{:02}:{:02}:{:02} UTC  {line}\n",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    );
    eprint!("{line}");
    let dir = output_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("progress.log"))
    {
        // One write, so lines of tests running in parallel do not mix.
        let _ = file.write_all(line.as_bytes());
    }
}

/// Opens `build`'s view in a headless window, connects a screen reader to
/// it, draws the frame that builds the tree, and runs `body` against it.
///
/// GPUI panics in a debug build on a tree it cannot build (two nodes with one
/// id, a focused node that was never registered as focusable). A panic is
/// caught and reported as a finding of `panic_rule`, so one page cannot stop
/// the audit of the others.
fn audit(
    cx: &mut TestAppContext,
    panic_rule: &'static str,
    build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static,
    body: impl FnOnce(&mut VisualTestContext) -> Vec<Violation>,
) -> Vec<Violation> {
    let handle: AnyWindowHandle = cx
        .open_window(VIEWPORT, move |window, cx| {
            let view = build(window, cx);
            Root::new(view, window, cx)
        })
        .into();
    let mut window = VisualTestContext::from_window(handle, cx);
    let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
        window.simulate_accessibility_activation();
        draw(&mut window);
        body(&mut window)
    }));
    let violations = result.unwrap_or_else(|payload| {
        let text = payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string()))
            .unwrap_or_else(|| "a panic with no message".into());
        vec![Violation {
            rule: panic_rule,
            key: "Window@page".into(),
            message: format!("GPUI panicked while the page was audited: {text}"),
        }]
    });
    let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
        window.update(|window, _| window.remove_window());
        window.run_until_parked();
    }));
    violations
}

fn draw(window: &mut VisualTestContext) {
    window.run_until_parked();
    window.update(|window, cx| window.render_frame(cx));
}

/// The tree of the last frame, without the disabled flag.
fn read(window: &mut VisualTestContext) -> Tree {
    window.update(|window, _| {
        assert!(window.is_a11y_active(), "the window has no screen reader");
        let json = window
            .debug_a11y_tree_json()
            .expect("an active window keeps its last tree");
        Tree::parse(&json)
    })
}

/// The tree of the last frame, with the disabled flag joined in for every
/// node.
fn read_joined(window: &mut VisualTestContext) -> Tree {
    let mut tree = read(window);
    window.update(|window, _| tree.join_disabled(&window.elements()));
    tree
}

/// The tree of the last frame, with the disabled flag of the focused node.
/// A node that `start`, the page's tree read with every flag, has as enabled
/// is taken as enabled; anything else is looked up in the element snapshots,
/// since opening things on the way round can enable what was disabled.
/// Snapshotting every element at every Tab stop is a large part of what a
/// walk would cost.
/// For a focused `Menu`, resolves its active descendant row when it lies inside
/// that menu; otherwise returns `tree.focus`.
fn effective_focus(tree: &Tree) -> Option<usize> {
    let focus = tree.focus?;
    if tree.nodes[focus].is("Menu")
        && let Some(active) = tree.active_descendant
        && tree.contains(focus, active)
    {
        return Some(active);
    }
    Some(focus)
}

fn read_focus(window: &mut VisualTestContext, start: &Tree) -> Tree {
    let mut tree = read(window);
    for focus in [tree.focus, effective_focus(&tree)].into_iter().flatten() {
        let known = start
            .by_id(tree.nodes[focus].id)
            .and_then(|node| start.nodes[node].disabled);
        match known {
            Some(false) => tree.nodes[focus].disabled = Some(false),
            _ => window.update(|window, _| tree.join_disabled_of(focus, &window.elements())),
        }
    }
    tree
}

/// Presses `key` and draws until the page has settled: gpui-kit's `press`
/// (a frame, the key down and up, a frame), the effects that leaves, and the
/// frame they ask for. A lighter press of one frame was tried and is not
/// enough: a Calendar and a Drawer then read as traps that they are not.
fn press(window: &mut VisualTestContext, key: &str) {
    window.update(|window, cx| window.press(key, cx));
    window.run_until_parked();
    window.update(|window, cx| window.render_frame(cx));
}

fn focused(window: &mut VisualTestContext) -> Option<FocusHandle> {
    window.update(|window, cx| window.focused(cx))
}

/// The findings of one test over every page, and the exceptions they meet.
struct Report {
    test: String,
    /// Whether a line of exceptions.txt that matches nothing is a failure.
    /// A bounded walk does not reach every finding, so it cannot say.
    exact: bool,
    prefixes: &'static [&'static str],
    findings: BTreeMap<String, Vec<Violation>>,
    pages: Vec<&'static str>,
    nodes: usize,
    notes: Vec<String>,
}

impl Report {
    fn new(test: impl Into<String>, prefixes: &'static [&'static str]) -> Self {
        Self {
            test: test.into(),
            exact: true,
            prefixes,
            findings: BTreeMap::new(),
            pages: Vec::new(),
            nodes: 0,
            notes: Vec::new(),
        }
    }

    fn add(&mut self, page: &'static str, mut violations: Vec<Violation>) {
        violations.sort();
        violations.dedup();
        self.pages.push(page);
        self.findings.insert(page.to_string(), violations);
    }

    /// Every finding no exception explains and every exception that explains
    /// nothing, as the text of a failure (empty when there is none); prints
    /// and writes the summary either way.
    #[must_use]
    fn finish(self) -> String {
        let exceptions = exceptions::load();
        let mut used = vec![false; exceptions.len()];
        let mut unexplained = String::new();
        let mut summary = String::new();
        let mut total = 0;
        let mut excepted = 0;
        for (page, violations) in &self.findings {
            for violation in violations {
                total += 1;
                let line = exceptions
                    .iter()
                    .position(|exception| exception.matches(page, violation));
                match line {
                    Some(line) => {
                        used[line] = true;
                        excepted += 1;
                        let _ = writeln!(
                            summary,
                            "excepted  {page} {} {}  ({})",
                            violation.rule, violation.message, exceptions[line].line
                        );
                    }
                    None => {
                        let _ = writeln!(
                            unexplained,
                            "{page} {} {}\n    {}",
                            violation.rule, violation.key, violation.message
                        );
                        let _ = writeln!(
                            summary,
                            "FINDING   {page} {} {}",
                            violation.rule, violation.message
                        );
                    }
                }
            }
        }
        let every_page: Vec<&str> = pages::destinations().map(|page| page.slug).collect();
        let stale: Vec<&Exception> = exceptions
            .iter()
            .zip(&used)
            .filter(|(exception, used)| {
                self.exact
                    && !**used
                    && exception.applies_to(&self.pages, self.prefixes)
                    && exception.covered_by(&self.pages, &every_page)
            })
            .map(|(exception, _)| exception)
            .collect();
        let unused = if self.exact {
            format!("{} exception lines unused", stale.len())
        } else {
            "unused exception lines not checked (bounded walk)".to_string()
        };
        let header = format!(
            "{}: {} pages, {} nodes, {} findings, {} of them excepted, {unused}",
            self.test,
            self.pages.len(),
            self.nodes,
            total,
            excepted,
        );
        let mut text = format!("{header}\n");
        for note in &self.notes {
            let _ = writeln!(text, "note      {note}");
        }
        text.push_str(&summary);
        let dir = output_dir();
        std::fs::create_dir_all(&dir).expect("the output directory can be made");
        std::fs::write(dir.join(format!("{}.txt", self.test)), &text)
            .expect("the report can be written");
        println!("{text}");

        let mut failure = String::new();
        if !unexplained.is_empty() {
            let _ = writeln!(
                failure,
                "findings that exceptions.txt does not explain (fix the component, or add \
                 `<page> <rule> <node>  # cause` with the cause):\n{unexplained}"
            );
        }
        if !stale.is_empty() {
            let _ = writeln!(
                failure,
                "exception lines that no longer apply (remove them):"
            );
            for exception in stale {
                let _ = writeln!(
                    failure,
                    "  exceptions.txt:{}: {}",
                    exception.line, exception.text
                );
            }
        }
        if failure.is_empty() {
            String::new()
        } else {
            format!("{header}\n{failure}")
        }
    }
}

#[gpui_fluent_ui::test]
fn the_tree_of_every_page_follows_the_rules(cx: &mut TestAppContext) {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the bundled font registers"));
    let mut report = Report::new("tree", TREE_RULES);
    let dir = output_dir().join("gpui");
    std::fs::create_dir_all(&dir).expect("the output directory can be made");
    for page in selected_pages() {
        progress(&format!("tree: {}", page.slug));
        let violations = audit(
            cx,
            "structure.panic",
            move |window, cx| {
                cx.new(|cx| Gallery::new(page, Brand::default(), window, cx))
                    .into()
            },
            |window| {
                let tree = read_joined(window);
                report.nodes += tree.nodes.len();
                let mut violations = rules::names(&tree);
                violations.extend(rules::repeated_text(&tree));
                violations.extend(rules::decorations(&tree));
                violations.extend(rules::states(&tree));
                violations.extend(rules::structure(&tree));
                // Static text has no disabled state to know: a label or a
                // heading is not counted.
                let unmatched = tree
                    .nodes
                    .iter()
                    .filter(|node| {
                        node.disabled.is_none() && !node.is_any(&["Window", "Label", "Heading"])
                    })
                    .count();
                if unmatched > 0 {
                    report.notes.push(format!(
                        "{}: {unmatched} of {} nodes matched no observed element, so whether \
                         they are disabled is not known",
                        page.slug,
                        tree.nodes.len()
                    ));
                }
                std::fs::write(dir.join(format!("{}.txt", page.slug)), tree.dump())
                    .expect("the tree can be written");
                violations
            },
        );
        report.add(page.slug, violations);
    }
    let failure = report.finish();
    assert!(failure.is_empty(), "{failure}");
}

/// The control a focused node stands for: the composite it is a member of,
/// or itself.
fn unit(tree: &Tree, node: usize) -> usize {
    tree.ancestors(node)
        .filter(|&ancestor| tree.nodes[ancestor].is_any(COMPOSITES))
        .last()
        .unwrap_or(node)
}

/// One Tab stop of a walk.
struct Stop {
    handle: FocusHandle,
    /// The node GPUI says is focused, if the focused element has one.
    node: Option<u64>,
    /// The kinds of control the stop is on: its own, its composite's and
    /// those of what holds it.
    kinds: Vec<String>,
    /// The node as a report names it.
    described: String,
}

/// The kind of control a node is: its role and the first segment of its
/// element id. A page's specimens are one kind (`Button@button` for
/// `button/primary/medium/rest`), and a component's part is another
/// (`Button@clearIcon`).
fn kind(node: &Node) -> String {
    let id = node.element_id();
    format!("{}@{}", node.role, id.split('/').next().unwrap_or(""))
}

/// How far a walk goes. See the top of the file.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// At most this many Tab presses a page.
    Bounded(usize),
    /// Round the whole page.
    Full,
}

fn mode() -> Mode {
    match std::env::var("A11Y_WALK").as_deref() {
        Ok("full") => Mode::Full,
        Ok("") | Err(_) => {
            let presses = std::env::var("A11Y_WALK_PRESSES")
                .ok()
                .map(|text| text.parse().expect("A11Y_WALK_PRESSES is a number"))
                .unwrap_or(BOUNDED_PRESSES);
            Mode::Bounded(presses)
        }
        Ok(other) => panic!("A11Y_WALK is `full` or unset, not `{other}`"),
    }
}

/// How a walk ended.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// The focus came back to the first stop, or the page has no stop.
    Round,
    /// Tab stayed put, cycled, or never came back in `MAX_PRESSES`.
    Trapped,
    /// A bounded walk used its presses before coming back.
    Bounded,
}

/// Presses Tab from the top of the page until the focus comes back to the
/// first stop. Returns the stops and the walk's own findings.
///
/// A frame registers only the tab stops it draws, so a long page has more
/// stops than any one frame counts, and the walk is not limited by that
/// count. It ends when the focus comes back to the first stop, comes back to
/// any other (a cycle), stays put, or leaves nothing focused; `MAX_PRESSES`
/// only stops a walk that keeps finding new stops for ever. A bounded walk
/// stops after its presses, which is not a finding.
///
/// `has_exit` says whether `exceptions.txt` gives the node of that key a
/// `keyboard.exit` line: a control that keeps Tab and is left with Escape
/// and then Tab. Only there does the walk press anything but Tab.
fn walk(
    window: &mut VisualTestContext,
    mode: Mode,
    has_exit: impl Fn(&str) -> bool,
) -> (Vec<Stop>, Vec<Violation>, Tree, End) {
    let start = read_joined(window);
    let mut stops: Vec<Stop> = Vec::new();
    let mut out = Vec::new();
    let mut most = start.tab_stops;
    let mut presses = 0;
    let mut closed = false;
    let mut trapped = false;
    let limit = match mode {
        Mode::Bounded(presses) => presses,
        Mode::Full => MAX_PRESSES,
    };
    while presses < limit {
        presses += 1;
        press(window, "tab");
        let Some(mut handle) = focused(window) else {
            // A page with nothing to focus has nothing to lose.
            if most > 0 {
                out.push(Violation {
                    rule: "keyboard.lost",
                    key: "Window@page".into(),
                    message: format!("Tab {} left nothing focused", stops.len() + 1),
                });
            }
            closed = true;
            break;
        };
        let mut tree = read_focus(window, &start);
        most = most.max(tree.tab_stops);
        let key_of = |tree: &Tree| {
            tree.focus
                .map(|node| tree.nodes[node].key())
                .unwrap_or_else(|| "Window@page".into())
        };
        let mut key = key_of(&tree);
        // Tab that leaves the focus where it was, on a page with somewhere
        // else to go, is a trap: a multi-line field that types a tab
        // character, say.
        if most > 1 && stops.last().is_some_and(|last| last.handle == handle) {
            let stayed = format!(
                "Tab {} left the focus where it was, on stop {} ({})",
                stops.len() + 1,
                stops.len(),
                stops.last().map_or("", |stop| stop.described.as_str())
            );
            // A control that keeps Tab for its own use, and says how the
            // keyboard leaves it instead, is tried that way. It is still
            // reported, under its own rule, so the stop stays in the report.
            let exit = has_exit(&key);
            let mut left = None;
            if exit {
                press(window, "escape");
                presses += 1;
                press(window, "tab");
                left = focused(window).filter(|now| *now != handle);
            }
            let Some(now) = left else {
                out.push(Violation {
                    rule: "keyboard.trap",
                    key,
                    message: if exit {
                        format!("{stayed}, and Escape and then Tab left it there too")
                    } else {
                        format!("{stayed}; the page registers {most} tab stops")
                    },
                });
                trapped = true;
                closed = true;
                break;
            };
            out.push(Violation {
                rule: EXIT_RULE,
                key,
                message: format!("{stayed}; Escape and then Tab moved it on"),
            });
            handle = now;
            tree = read_focus(window, &start);
            most = most.max(tree.tab_stops);
            key = key_of(&tree);
        }
        if let Some(first) = stops.first() {
            if first.handle == handle {
                closed = true;
                break;
            }
            if let Some(again) = stops.iter().position(|stop| stop.handle == handle) {
                out.push(Violation {
                    rule: "keyboard.trap",
                    key,
                    message: format!(
                        "Tab {} came back to stop {} before the first stop: the rest of the page cannot be reached",
                        stops.len() + 1,
                        again + 1
                    ),
                });
                trapped = true;
                closed = true;
                break;
            }
        }
        let effective = effective_focus(&tree);
        match effective {
            None => out.push(Violation {
                rule: "keyboard.no-node",
                key: "Window@page".into(),
                message: format!(
                    "Tab {} focused an element with no accessibility node: a screen reader announces the window instead",
                    stops.len() + 1
                ),
            }),
            Some(node) => {
                if tree.nodes[node].disabled == Some(true) {
                    out.push(Violation::new(
                        "keyboard.disabled",
                        &tree.nodes[node],
                        "Tab stopped on a disabled control",
                    ));
                }
            }
        }
        let kinds = effective.map_or_else(Vec::new, |node| {
            let mut kinds = vec![
                kind(&tree.nodes[node]),
                kind(&tree.nodes[unit(&tree, node)]),
            ];
            kinds.extend(
                tree.ancestors(node)
                    .map(|ancestor| kind(&tree.nodes[ancestor])),
            );
            kinds
        });
        stops.push(Stop {
            node: effective.map(|node| tree.nodes[node].id),
            handle,
            kinds,
            described: effective
                .map_or_else(|| "no node".to_string(), |node| tree.nodes[node].describe()),
        });
    }
    if !closed && !stops.is_empty() && mode == Mode::Full {
        trapped = true;
        out.push(Violation {
            rule: "keyboard.trap",
            key: "Window@page".into(),
            message: format!(
                "Tab did not come back to the first stop in {presses} presses; one frame registered at most {most} tab stops"
            ),
        });
    }
    let end = if trapped {
        End::Trapped
    } else if closed || stops.is_empty() {
        End::Round
    } else {
        End::Bounded
    };
    (stops, out, start, end)
}

/// The rule of a stop Tab stays on and Escape and then Tab leaves.
const EXIT_RULE: &str = "keyboard.exit";

/// Whether `exceptions.txt` says the node `key` of `page` keeps Tab and is
/// left with Escape and then Tab.
fn has_exit(exceptions: &[Exception], page: &str, key: &str) -> bool {
    let exit = Violation {
        rule: EXIT_RULE,
        key: key.to_string(),
        message: String::new(),
    };
    exceptions
        .iter()
        .any(|exception| exception.rule == EXIT_RULE && exception.matches(page, &exit))
}

/// The most Tab presses a full walk makes.
const MAX_PRESSES: usize = 3000;

/// The Tab presses of a bounded walk, unless `A11Y_WALK_PRESSES` says.
const BOUNDED_PRESSES: usize = 48;

/// How many tests the pages are shared between, to walk in parallel.
const SHARDS: usize = 6;

/// The keyboard and the overlays, from one walk of each of a share of the
/// pages: Tab round the page, and at each stop that can open something, Enter
/// and Escape (`probe`). The findings go to two reports, `keyboard-<shard>`
/// and `overlays-<shard>`.
fn walk_shard(cx: &mut TestAppContext, shard: usize) {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the bundled font registers"));
    let mode = mode();
    let all: Vec<&'static Page> = pages::destinations().collect();
    let pages: Vec<&'static Page> = selected_pages()
        .into_iter()
        .filter(|page| {
            let index = all.iter().position(|each| each.slug == page.slug);
            index.is_some_and(|index| index % SHARDS == shard)
        })
        .collect();
    let exceptions = exceptions::load();
    let mut keyboard = Report::new(format!("keyboard-{shard}"), KEYBOARD_RULES);
    let mut overlays = Report::new(format!("overlays-{shard}"), OVERLAY_RULES);
    keyboard.exact = mode == Mode::Full;
    overlays.exact = mode == Mode::Full;
    for page in pages {
        progress(&format!("walk {shard}: {} starts", page.slug));
        let mut seen = Vec::new();
        let mut probed = HashSet::new();
        let violations = audit(
            cx,
            "keyboard.panic",
            move |window, cx| (page.open)(window, cx),
            |window| {
                // Pass 1: pure Tab walk on the unmutated page so pressing Enter
                // on live-example dismiss/remove buttons never deletes stop 1 or
                // shifts focus past later stops during reachability/trap checks.
                let (stops, mut violations, tree, end) =
                    walk(window, mode, |key| has_exit(&exceptions, page.slug, key));
                keyboard.nodes += tree.nodes.len();
                overlays.nodes += tree.nodes.len();
                // What Tab reached, as nodes of the tree before the walk.
                let reached: Vec<usize> = stops
                    .iter()
                    .filter_map(|stop| stop.node.and_then(|id| tree.by_id(id)))
                    .collect();
                let reached_units: HashSet<usize> =
                    reached.iter().map(|&node| unit(&tree, node)).collect();
                let operable = |node: &Node| {
                    (node.focusable() || (node.is_any(INTERACTIVE) && node.clickable()))
                        && node.disabled != Some(true)
                };
                // Only a walk that came round can say what Tab never
                // reaches. After a trap that is the trap's doing, reported
                // once as the trap; a bounded walk says which kinds of
                // control it did not get to.
                let check = if end == End::Round {
                    tree.in_order()
                } else {
                    Vec::new()
                };
                match end {
                    End::Round => {}
                    End::Trapped => keyboard.notes.push(format!(
                        "{}: the walk was trapped, so unreached controls are not listed",
                        page.slug
                    )),
                    End::Bounded => {
                        let stopped: HashSet<&String> =
                            stops.iter().flat_map(|stop| &stop.kinds).collect();
                        let mut kinds: Vec<String> = tree
                            .in_order()
                            .into_iter()
                            .filter(|&index| operable(&tree.nodes[index]))
                            .map(|index| kind(&tree.nodes[unit(&tree, index)]))
                            .collect();
                        kinds.sort();
                        kinds.dedup();
                        let missed: Vec<&str> = kinds
                            .iter()
                            .filter(|kind| !stopped.contains(kind))
                            .map(String::as_str)
                            .collect();
                        keyboard.notes.push(format!(
                            "{}: bounded walk; Tab stopped on {} of the page's {} kinds of \
                             control, and whether Tab comes back, and what it never reaches, \
                             was not checked. Not stopped on: {}",
                            page.slug,
                            kinds.len() - missed.len(),
                            kinds.len(),
                            if missed.is_empty() {
                                "none".to_string()
                            } else {
                                missed.join(", ")
                            }
                        ));
                    }
                }
                for index in check {
                    let node = &tree.nodes[index];
                    if !operable(node) {
                        continue;
                    }
                    // A composite whose controls are all disabled (the tags
                    // of a disabled TagPicker) has nothing to reach.
                    let controls: Vec<usize> = tree
                        .descendants(index)
                        .into_iter()
                        .filter(|&each| tree.nodes[each].is_any(INTERACTIVE))
                        .collect();
                    if node.is_any(COMPOSITES)
                        && !controls.is_empty()
                        && controls
                            .iter()
                            .all(|&each| tree.nodes[each].disabled == Some(true))
                    {
                        continue;
                    }
                    let member = unit(&tree, index);
                    // Reached: Tab stopped on it, on its composite, on
                    // something holding it, or inside it (a combobox whose
                    // text field takes the focus).
                    let reached = reached_units.contains(&member)
                        || reached
                            .iter()
                            .any(|&stop| tree.contains(stop, index) || tree.contains(index, stop));
                    if !reached {
                        violations.push(Violation::new(
                            "keyboard.unreached",
                            node,
                            if member == index {
                                "an enabled control Tab never reaches".to_string()
                            } else {
                                format!(
                                    "an enabled control in {}, which Tab never reaches",
                                    tree.nodes[member].key()
                                )
                            },
                        ));
                    }
                }
                keyboard.notes.push(format!(
                    "{}: {} tab stops reached, {} registered in the first frame",
                    page.slug,
                    stops.len(),
                    tree.tab_stops
                ));

                // Pass 2: probe each opener stop reached by the walk. Focusing
                // each recorded handle directly keeps earlier mutating actions
                // (like dismissing a sample banner or tag) from derailing the
                // rest of the page's overlay probes.
                for stop in &stops {
                    let Some(expected_id) = stop.node else {
                        continue;
                    };
                    if let Some(start_node) = tree.by_id(expected_id) {
                        let node = &tree.nodes[start_node];
                        if !is_opener(node) || node.disabled == Some(true) {
                            continue;
                        }
                        if mode != Mode::Full && probed.contains(&kind(node)) {
                            continue;
                        }
                    }
                    window.update(|window, cx| stop.handle.focus(window, cx));
                    draw(window);
                    let current = read_focus(window, &tree);
                    let Some(node_idx) = effective_focus(&current) else {
                        continue;
                    };
                    if current.nodes[node_idx].id != expected_id {
                        continue;
                    }
                    let node = &current.nodes[node_idx];
                    if !is_opener(node) || node.disabled == Some(true) {
                        continue;
                    }
                    let again = !probed.insert(kind(node));
                    if again && mode != Mode::Full {
                        continue;
                    }
                    let found = probe(window, &current, node_idx, page.slug, &mut seen);
                    violations.extend(found);
                }

                violations
            },
        );
        let (opened, walked): (Vec<Violation>, Vec<Violation>) = violations
            .into_iter()
            .partition(|violation| violation.rule.starts_with("overlay."));
        if seen.is_empty() {
            overlays.notes.push(format!(
                "{}: Enter opened nothing at any Tab stop",
                page.slug
            ));
        }
        for what in seen {
            overlays.notes.push(format!("{}: {what}", page.slug));
        }
        progress(&format!(
            "walk {shard}: {} done, {} findings",
            page.slug,
            walked.len() + opened.len()
        ));
        keyboard.add(page.slug, walked);
        overlays.add(page.slug, opened);
    }
    let failures = [keyboard.finish(), overlays.finish()];
    let failure = failures.join("\n");
    assert!(failure.trim().is_empty(), "{failure}");
}

/// One test for each share of the pages, so the harness walks them in
/// parallel: a page is in the share its place in the gallery's list, modulo
/// `SHARDS`, names.
macro_rules! walks {
    ($($name:ident: $shard:expr),* $(,)?) => {$(
        #[gpui_fluent_ui::test]
        fn $name(cx: &mut TestAppContext) {
            walk_shard(cx, $shard);
        }
    )*};
}

walks! {
    walk_pages_0_of_6: 0,
    walk_pages_1_of_6: 1,
    walk_pages_2_of_6: 2,
    walk_pages_3_of_6: 3,
    walk_pages_4_of_6: 4,
    walk_pages_5_of_6: 5,
}

/// Whether `node` can open a popup/overlay when activated with Enter.
fn is_opener(node: &Node) -> bool {
    if GALLERY_DISCLOSURE_IDS.contains(&node.element_id().as_str()) {
        return false;
    }
    node.is_any(OPENERS) || (node.expanded == Some(false) && !node.is_any(&["TreeItem", "Row"]))
}

/// A menu and its initially open submenu are siblings in the tree. The
/// expanded item identifies the parent regardless of the order of the nodes.
fn menu_pair<'a>(tree: &'a Tree, popups: &[usize]) -> Option<(&'a Node, &'a Node, &'a Node)> {
    let &[a, b] = popups else { return None };
    if !tree.nodes[a].is("Menu") || !tree.nodes[b].is("Menu") {
        return None;
    }
    for (parent, child) in [(a, b), (b, a)] {
        for index in tree.descendants(parent) {
            let item = &tree.nodes[index];
            if item.is("MenuItem") && item.expanded == Some(true) {
                return Some((&tree.nodes[parent], &tree.nodes[child], item));
            }
        }
    }
    None
}

fn escape(window: &mut VisualTestContext) -> Tree {
    press(window, "escape");
    draw(window);
    read(window)
}

/// Check that Enter moves focus inside and Escape returns it to each opener.
fn probe(
    window: &mut VisualTestContext,
    before: &Tree,
    trigger: usize,
    page: &str,
    seen: &mut Vec<String>,
) -> Vec<Violation> {
    let node = &before.nodes[trigger];
    if !is_opener(node) || node.disabled == Some(true) {
        return Vec::new();
    }
    let trigger_id = node.id;
    let existing: HashSet<u64> = before.nodes.iter().map(|node| node.id).collect();
    press(window, "enter");
    // A surface can move the focus in on a callback deferred past its first
    // frame (Drawer does), so the tree is read from the frame after.
    draw(window);
    let opened = read(window);
    let popups: Vec<usize> = (0..opened.nodes.len())
        .filter(|&index| {
            let node = &opened.nodes[index];
            node.is_any(OVERLAYS)
                && !existing.contains(&node.id)
                && !opened.ancestors(index).any(|ancestor| {
                    opened.nodes[ancestor].is_any(OVERLAYS)
                        && !existing.contains(&opened.nodes[ancestor].id)
                })
        })
        .collect();
    if popups.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let opener_node = &before.nodes[trigger];
    let mut described = Vec::new();
    for &popup in &popups {
        let what = &opened.nodes[popup];
        described.push(what.describe());
        // The first time a page opens a surface, its tree is kept as
        // evidence of what a screen reader is given while it is open.
        let first = !seen.iter().any(|line| line.ends_with(&what.key()));
        seen.push(format!("{} opened {}", opener_node.describe(), what.key()));
        if first {
            let dir = output_dir().join("opened");
            std::fs::create_dir_all(&dir).expect("the output directory can be made");
            let name = format!("{}--{}.txt", page, what.element_id().replace('/', "_"));
            std::fs::write(dir.join(name), opened.dump()).expect("the tree can be written");
        }
    }
    // Several surfaces can open at once (a specimen that shows its submenu
    // open); the focus has to be in one of them. A non-empty menu must also
    // report an active descendant inside itself. A list may leave the focus
    // on its trigger and name the highlighted option its active descendant.
    let holds = popups.iter().any(|&popup| {
        let focus_inside = opened
            .focus
            .is_some_and(|focus| opened.contains(popup, focus));
        let active_inside = opened
            .active_descendant
            .is_some_and(|active| opened.contains(popup, active));
        if opened.nodes[popup].is("Menu") {
            let has_items = opened.descendants(popup).into_iter().any(|child| {
                opened.nodes[child].is_any(&["MenuItem", "MenuItemCheckBox", "MenuItemRadio"])
            });
            focus_inside && (!has_items || active_inside)
        } else {
            focus_inside || (opened.nodes[popup].is("ListBox") && active_inside)
        }
    });
    if !holds {
        let now = opened
            .focus
            .map(|focus| opened.nodes[focus].describe())
            .unwrap_or_else(|| "nothing with a node".into());
        out.push(Violation::new(
            "overlay.focus",
            opener_node,
            format!(
                "Enter opened {} and neither the focus nor an active descendant is inside it; \
                 the focus is on {now}",
                described.join(" and ")
            ),
        ));
    }
    if let Some((parent, child, item)) = menu_pair(&opened, &popups) {
        let after = escape(window);
        if after.by_id(child.id).is_some() || after.by_id(parent.id).is_none() {
            out.push(Violation::new(
                "overlay.escape",
                opener_node,
                format!("the first Escape should close only {}", child.describe()),
            ));
            return out;
        }
        if !effective_focus(&after).is_some_and(|focus| {
            let focused = &after.nodes[focus];
            focused.id == item.id && focused.expanded == Some(false)
        }) {
            out.push(Violation::new(
                "overlay.return",
                opener_node,
                format!(
                    "the first Escape should focus {} in its collapsed state",
                    item.describe()
                ),
            ));
        }
    }
    let after = escape(window);
    let still_open: Vec<usize> = popups
        .iter()
        .copied()
        .filter(|&popup| after.by_id(opened.nodes[popup].id).is_some())
        .collect();
    if !still_open.is_empty() {
        for popup in still_open {
            out.push(Violation::new(
                "overlay.escape",
                opener_node,
                format!("Escape did not close {}", opened.nodes[popup].describe()),
            ));
        }
        return out;
    }
    let back = effective_focus(&after).map(|focus| after.nodes[focus].id) == Some(trigger_id);
    if !back {
        let now = effective_focus(&after)
            .map(|focus| after.nodes[focus].describe())
            .unwrap_or_else(|| "nothing with a node".into());
        out.push(Violation::new(
            "overlay.return",
            opener_node,
            format!("after Escape the focus is on {now}, not on the control that opened it"),
        ));
    }
    out
}
