//! Shared fixtures for the UI integration tests.
//!
//! Every test mounts real components in a headless window under a Base
//! [`Root`], drives them with native events through `gpui_kit::test`, and reads
//! back what the last completed frame laid out and painted.

// Each test binary compiles this module and uses a different part of it.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Background, Bounds, Context, ElementId,
    Hsla, IntoElement, ParentElement as _, Pixels, Point, Render, Size, Styled as _,
    TestAppContext, Window, div, point, px, size,
};
use serde_json::{Map, Value};

/// The space the fixture leaves around its content, so nothing under test
/// touches a window edge.
pub const MARGIN: Pixels = px(20.);

/// A window large enough for any single control.
pub const SMALL_WINDOW: Size<Pixels> = size(px(640.), px(480.));

type RenderFn = Box<dyn Fn(&mut Window, &mut Context<Fixture>) -> Vec<AnyElement>>;

/// The view under a test window: a column of whatever the test renders.
///
/// Children keep their intrinsic width (`items_start`), so a control's
/// measured width is its own and not the column's.
pub struct Fixture {
    render: RenderFn,
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.))
            .p(MARGIN)
            .children((self.render)(window, cx))
    }
}

/// Initializes the Fluent layer, opens a headless window of `viewport` under a
/// Base `Root`, and draws its first frame.
pub fn mount(
    cx: &mut TestAppContext,
    viewport: Size<Pixels>,
    render: impl Fn(&mut Window, &mut Context<Fixture>) -> Vec<AnyElement> + 'static,
) -> AnyWindowHandle {
    cx.update(fluent_components::init);
    let handle: AnyWindowHandle = cx
        .open_window(viewport, |window, cx| {
            let fixture = cx.new(|_| Fixture {
                render: Box::new(render),
            });
            Root::new(fixture, window, cx)
        })
        .into();
    on(cx, handle, |window, cx| window.render_frame(cx));
    handle
}

/// Runs `f` against the test window.
pub fn on<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.update_window(handle, |_, window, cx| f(window, cx))
        .expect("the test window is open")
}

/// The bounds the last frame gave the observed element `id`.
pub fn bounds_of(window: &Window, id: impl Into<ElementId>) -> Bounds<Pixels> {
    window.find(id).bounds()
}

/// Identity builder helper for tests that take a `configure` callback.
pub fn unchanged<T>(value: T) -> T {
    value
}

/// Run scheduled work without forcing a draw that could hide a missing refresh.
pub fn settle_frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.run_until_parked();
    for _ in 0..6 {
        if on(cx, handle, |window, cx| window.simulate_next_frame(cx)) == 0 {
            return;
        }
        cx.run_until_parked();
    }
    panic!("frame callbacks did not settle with reduced motion");
}

/// Whether the last frame painted a standard Fluent focus ring.
pub fn has_focus_ring(window: &Window, cx: &App) -> bool {
    let theme = cx.fluent();
    painted_boxes(window).iter().any(|painted| {
        painted.border_color == theme.colors.stroke_focus_2
            && painted.has_uniform_border(theme.stroke.thick)
    })
}

/// Whether the observed element `id` currently holds keyboard focus.
pub fn is_focused(window: &Window, id: impl Into<ElementId>) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

/// Activates GPUI's accessibility tree on `handle` so `debug_a11y_tree_json`
/// and active-descendant assertions can read the tree of every subsequent frame.
pub fn enable_a11y(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    gpui_kit::VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
}

/// Whether `id` is currently the active menu item reported via
/// `active_descendant_focus` on a focused `Role::Menu` surface.
pub fn is_menu_active(window: &Window, id: impl Into<ElementId>) -> bool {
    let json = window
        .debug_a11y_tree_json()
        .expect("is_menu_active requires accessibility activation on the test window");
    let tree: Value = serde_json::from_str(&json).expect("valid a11y JSON");
    let Some(gpui_focus) = tree["gpui_focus"].as_str() else {
        return false;
    };
    if tree["nodes"][gpui_focus]["aria"]["role"].as_str() != Some("Menu") {
        return false;
    }
    let Some(active_id) = tree["active_descendant_focus"].as_str() else {
        return false;
    };
    let wanted = format!("{:?}", id.into());
    tree["nodes"][active_id]["element_id"].as_str() == Some(wanted.as_str())
}

/// Asserts that `expected_id` is currently the active menu item reported via
/// `active_descendant_focus` on a focused `Role::Menu` surface.
#[track_caller]
pub fn assert_menu_active(window: &Window, expected_id: impl Into<ElementId>) {
    let expected = expected_id.into();
    let wanted = format!("{expected:?}");
    let json = window
        .debug_a11y_tree_json()
        .expect("assert_menu_active requires accessibility activation on the test window");
    let tree: Value = serde_json::from_str(&json).expect("valid a11y JSON");
    let gpui_focus = tree["gpui_focus"]
        .as_str()
        .expect("expected a focused Menu node");
    assert_eq!(
        tree["nodes"][gpui_focus]["aria"]["role"].as_str(),
        Some("Menu"),
        "expected GPUI focus on a Menu surface, got {}",
        tree["nodes"][gpui_focus]
    );
    let active_id = tree["active_descendant_focus"].as_str().unwrap_or_else(|| {
        panic!(
            "expected active_descendant_focus to be {wanted}, got none (gpui_focus={})",
            tree["nodes"][gpui_focus]
        )
    });
    assert_eq!(
        tree["nodes"][active_id]["element_id"].as_str(),
        Some(wanted.as_str()),
        "expected active menu item {wanted}, got {}",
        tree["nodes"][active_id]
    );
}

/// A box the last frame painted, in logical pixels.
#[derive(Clone, Debug)]
pub struct PaintedBox {
    pub bounds: Bounds<Pixels>,
    pub background: Background,
    pub border_color: Hsla,
    /// Top, right, bottom, left.
    pub border_widths: [Pixels; 4],
    /// Top-left, top-right, bottom-right, bottom-left.
    pub corner_radii: [Pixels; 4],
}

impl PaintedBox {
    pub fn has_background(&self, color: Hsla) -> bool {
        self.background == Background::from(color)
    }

    pub fn has_uniform_border(&self, width: Pixels) -> bool {
        self.border_widths.iter().all(|edge| *edge == width)
    }

    pub fn has_uniform_radius(&self, radius: Pixels) -> bool {
        self.corner_radii.iter().all(|corner| *corner == radius)
    }
}

/// Every background-or-border box in the last completed frame, in paint order.
///
/// This is the scene GPUI hands the renderer, read before rasterization: it
/// proves where a box was laid out and what it was told to paint, not what
/// pixels a GPU produced. Boxes are not clipped here.
pub fn painted_boxes(window: &Window) -> Vec<PaintedBox> {
    let scale = window.scale_factor();
    let logical = |scaled: gpui_kit::ScaledPixels| px(scaled.as_f32() / scale);
    window
        .painted_quads()
        .into_iter()
        .map(|quad| PaintedBox {
            bounds: Bounds::new(
                point(logical(quad.bounds.origin.x), logical(quad.bounds.origin.y)),
                size(
                    logical(quad.bounds.size.width),
                    logical(quad.bounds.size.height),
                ),
            ),
            background: quad.background,
            border_color: quad.border_color,
            border_widths: [
                logical(quad.border_widths.top),
                logical(quad.border_widths.right),
                logical(quad.border_widths.bottom),
                logical(quad.border_widths.left),
            ],
            corner_radii: [
                logical(quad.corner_radii.top_left),
                logical(quad.corner_radii.top_right),
                logical(quad.corner_radii.bottom_right),
                logical(quad.corner_radii.bottom_left),
            ],
        })
        .collect()
}

/// The painted boxes lying entirely inside `outer`.
pub fn painted_boxes_within(window: &Window, outer: Bounds<Pixels>) -> Vec<PaintedBox> {
    painted_boxes(window)
        .into_iter()
        .filter(|painted| {
            painted.bounds.left() >= outer.left()
                && painted.bounds.top() >= outer.top()
                && painted.bounds.right() <= outer.right()
                && painted.bounds.bottom() <= outer.bottom()
        })
        .collect()
}

/// The thumb of a Fluent scrollbar at rest inside `outer`: 6px wide with round
/// ends, in `colorScrollbarOverlay`.
pub fn scrollbar_thumb(window: &Window, outer: Bounds<Pixels>, cx: &App) -> Option<Bounds<Pixels>> {
    let theme = cx.fluent();
    let width = theme.spacing.horizontal.s_nudge;
    painted_boxes_within(window, outer)
        .into_iter()
        .find(|painted| {
            painted.has_background(theme.colors.scrollbar_overlay)
                && painted.bounds.size.width == width
                && painted.has_uniform_radius(width / 2.)
        })
        .map(|painted| painted.bounds)
}

/// One box per distinct bounds, keeping the first painted.
///
/// GPUI paints one element's box in several clipped pieces that share its
/// bounds, so a count of painted boxes is a count of these.
pub fn distinct_boxes(painted: Vec<PaintedBox>) -> Vec<PaintedBox> {
    let mut distinct: Vec<PaintedBox> = Vec::new();
    for candidate in painted {
        if !distinct.iter().any(|kept| kept.bounds == candidate.bounds) {
            distinct.push(candidate);
        }
    }
    distinct
}

/// The measured Fluent UI React v9 reference: geometry read with
/// `getComputedStyle` from the real render.
///
/// The four Phase 0 components are in `reference/manifest.json` and each Core
/// and Advanced component in `reference/manifests/<id>.json`. A case is found
/// by its name, whose first segment is its component's id, so a test never
/// names a file.
pub struct Reference {
    /// `reference/manifests/index.json`: which file records which component.
    index: Value,
    /// The contract files read so far, by their path under `reference/`.
    manifests: Mutex<HashMap<String, &'static Value>>,
}

/// The reference, with each of its files parsed once per test binary.
pub fn reference() -> &'static Reference {
    static REFERENCE: OnceLock<Reference> = OnceLock::new();
    REFERENCE.get_or_init(|| Reference {
        index: read_reference("manifests/index.json"),
        manifests: Mutex::new(HashMap::new()),
    })
}

fn read_reference(relative: &str) -> Value {
    let path = format!("{}/../../reference/{relative}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("reading the reference file {path}: {error}"));
    serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("parsing the reference file {path}: {error}"))
}

impl Reference {
    /// The contract file that records the component `id`.
    fn manifest(&self, id: &str) -> &'static Value {
        let phase_0 = &self.index["phase0"];
        let path = if phase_0["components"].get(id).is_some() {
            phase_0["manifest"].as_str()
        } else {
            // The index lists Core components under `components` and the
            // Advanced ones under `advanced`, in the same shape.
            ["components", "advanced"]
                .iter()
                .filter_map(|list| self.index[*list].as_array())
                .flatten()
                .find(|entry| entry["id"] == id)
                .and_then(|entry| entry["manifest"].as_str())
        }
        .unwrap_or_else(|| panic!("the reference has no component `{id}`"));
        let mut manifests = self
            .manifests
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        manifests
            .entry(path.to_owned())
            .or_insert_with(|| Box::leak(Box::new(read_reference(path))))
    }

    /// One measured case of the light theme, such as
    /// `button/secondary/medium/rest` or `switch/checked/medium/no-label/rest`.
    /// Geometry does not vary by theme.
    pub fn case(&self, name: &str) -> ReferenceCase {
        let id = name.split('/').next().unwrap_or_default();
        let manifest = self.manifest(id);
        let cases = manifest["themes"]["light"]
            .as_array()
            .expect("themes.light is a list of cases");
        let case = cases
            .iter()
            .find(|case| case["case"] == name)
            .unwrap_or_else(|| panic!("the reference has no case `{name}`"));
        ReferenceCase {
            name: name.to_owned(),
            rendered: rendered_size(&case["box"], name),
            offset: None,
            // Per-case objects are sparse: the effective style is the case's
            // own entries over its manifest's defaults.
            style: merged(&manifest["styleDefaults"]["style"], &case["style"]),
            parts: case["parts"].clone(),
            part_defaults: manifest["styleDefaults"]["parts"].clone(),
        }
    }
}

fn rendered_size(rendered: &Value, name: &str) -> Size<Pixels> {
    let side = |key: &str| {
        let value = rendered[key]
            .as_f64()
            .unwrap_or_else(|| panic!("`{name}` has no rendered box {key}"));
        px(value as f32)
    };
    size(side("width"), side("height"))
}

fn merged(defaults: &Value, overrides: &Value) -> Map<String, Value> {
    let mut style = defaults.as_object().cloned().unwrap_or_default();
    if let Some(overrides) = overrides.as_object() {
        style.extend(overrides.clone());
    }
    style
}

/// One element the reference capture measured.
pub struct ReferenceCase {
    name: String,
    rendered: Size<Pixels>,
    /// Where a part is in its case's box. A Core manifest records it; a
    /// Phase 0 part has only a size.
    offset: Option<Point<Pixels>>,
    style: Map<String, Value>,
    parts: Value,
    part_defaults: Value,
}

impl ReferenceCase {
    /// The element's rendered border box.
    pub fn rendered(&self) -> Size<Pixels> {
        self.rendered
    }

    /// Where a part's top-left corner is, from its case's top-left corner.
    /// `None` for a case, for a Phase 0 part, and for a pseudo-element in
    /// normal flow, none of which record one.
    pub fn offset(&self) -> Option<Point<Pixels>> {
        self.offset
    }

    /// A computed length, such as `minWidth` or `paddingLeft`.
    pub fn length(&self, property: &str) -> Pixels {
        let value = self.style.get(property).and_then(Value::as_str);
        let pixels = value
            .and_then(|value| value.strip_suffix("px"))
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or_else(|| {
                panic!(
                    "`{}` has no pixel length `{property}`: {value:?}",
                    self.name
                )
            });
        px(pixels)
    }

    /// A computed value as the browser wrote it, such as `fontWeight`.
    pub fn value(&self, property: &str) -> &str {
        self.style
            .get(property)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("`{}` has no `{property}`", self.name))
    }

    /// A named part of the element, such as a checkbox's `indicator`.
    pub fn part(&self, part: &str) -> ReferenceCase {
        let measured = &self.parts[part];
        assert!(measured.is_object(), "`{}` has no part `{part}`", self.name);
        let name = format!("{}#{part}", self.name);
        let coordinate = |key: &str| measured["box"][key].as_f64().map(|value| px(value as f32));
        ReferenceCase {
            rendered: rendered_size(&measured["box"], &name),
            offset: coordinate("x")
                .zip(coordinate("y"))
                .map(|(x, y)| point(x, y)),
            style: merged(&self.part_defaults[part], &measured["style"]),
            parts: Value::Null,
            part_defaults: Value::Null,
            name,
        }
    }
}

/// Check that the last frame exposed a focused node before opening a surface.
pub fn assert_accessible_focus(window: &Window) {
    assert!(window.is_a11y_active());
    let json = window
        .debug_a11y_tree_json()
        .expect("an accessibility tree");
    let tree: Value = serde_json::from_str(&json).expect("the tree is JSON");
    assert!(
        tree["gpui_focus"].is_string(),
        "no focused accessibility node"
    );
}

/// The tree a connected screen reader was last sent, as
/// `debug_a11y_tree_json` records it: each node's element id, as GPUI prints
/// it (`Name("files")`), and its `aria` facts. It holds what an
/// `ElementSnapshot` cannot read: places in a set, levels, row and column
/// indices, numbers.
pub fn announced(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(String, Value)> {
    gpui_kit::VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
    let json = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window
            .debug_a11y_tree_json()
            .expect("a tree was sent to assistive technology")
    });
    let tree: Value = serde_json::from_str(&json).expect("the tree is JSON");
    tree["nodes"]
        .as_object()
        .expect("the tree has nodes")
        .values()
        .map(|node| {
            let element = node["element_id"].as_str().unwrap_or_default().to_string();
            (element, node["aria"].clone())
        })
        .collect()
}

/// Check both combo box roles, including any unnamed controls, in the tree
/// sent to assistive technology.
#[track_caller]
pub fn assert_combobox_editor(
    nodes: &[(String, Value)],
    label: &str,
    placeholder: &str,
    value: &str,
    expanded: bool,
) {
    let boxes: Vec<_> = nodes
        .iter()
        .map(|(_, aria)| aria)
        .filter(|aria| matches!(aria["role"].as_str(), Some("ComboBox" | "EditableComboBox")))
        .collect();
    // GPUI Kit's Select still supplies a second node for popup activation.
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    let by_role = |role: &str| {
        boxes
            .iter()
            .copied()
            .find(|aria| aria["role"] == role)
            .unwrap_or_else(|| panic!("missing {role} in {boxes:?}"))
    };
    let editor = by_role("EditableComboBox");
    assert_eq!(editor["label"], label);
    assert_eq!(editor["placeholder"], placeholder);
    assert_eq!(editor["value"], value);
    assert_eq!(editor["expanded"], expanded);
    let supports = |node: &Value, action: &str| {
        node["on_action"]
            .as_array()
            .is_some_and(|actions| actions.iter().any(|a| a == action))
    };
    assert!(supports(editor, "Focus"));
    assert!(supports(editor, "SetValue"));
    assert!(supports(by_role("ComboBox"), "Click"));
    // The text run supplies the caret even in an empty field.
    assert!(
        nodes
            .iter()
            .any(|(_, aria)| aria["role"] == "TextRun" && aria["value"] == value)
    );
}

/// What assistive technology has as the focused element in the frame last
/// drawn: its label, and whether a container that has focus named it as its
/// active descendant. `"the window"` when no element is.
pub fn said(window: &Window) -> (bool, String) {
    let json = window
        .debug_a11y_tree_json()
        .expect("a tree was sent to assistive technology");
    let tree: Value = serde_json::from_str(&json).expect("the tree is JSON");
    let active = tree["active_descendant_focus"].as_str();
    match active.or_else(|| tree["gpui_focus"].as_str()) {
        Some(node) => {
            let label = tree["nodes"][node]["aria"]["label"].as_str();
            (active.is_some(), label.unwrap_or_default().to_owned())
        }
        None => (false, "the window".to_owned()),
    }
}

/// The `aria` facts of the one announced node whose element id is `name`.
pub fn announced_node(nodes: &[(String, Value)], name: &str) -> Value {
    let wanted = format!("Name({name:?})");
    let found: Vec<&Value> = nodes
        .iter()
        .filter(|(element, _)| *element == wanted)
        .map(|(_, aria)| aria)
        .collect();
    assert_eq!(found.len(), 1, "one node is `{name}`, found {found:?}");
    found[0].clone()
}

/// Activates `handle` and drains the resulting activation task so
/// `cx.active_window() == Some(handle)` and `window.is_window_active()` are
/// both true before foreground assertions run.
pub fn activate(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    on(cx, handle, |window, _| window.activate_window());
    cx.run_until_parked();
}

/// Reads every `Role::Status` node already present in `window`'s last drawn
/// accessibility tree without drawing or refreshing the window.
pub fn statuses_in_last_frame(window: &Window) -> Vec<(String, String, Value)> {
    let json = window
        .debug_a11y_tree_json()
        .expect("a tree was sent to assistive technology");
    let tree: Value = serde_json::from_str(&json).expect("the tree is JSON");
    tree["nodes"]
        .as_object()
        .expect("the tree has nodes")
        .values()
        .filter(|node| node["aria"]["role"] == "Status")
        .map(|node| {
            (
                node["accesskit_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                node["element_id"].as_str().unwrap_or_default().to_string(),
                node["aria"].clone(),
            )
        })
        .collect()
}

/// The nodes message bars and toasts are announced from, after an ordinary
/// draw: each one's AccessKit id and what is said of it, in order of its text.
pub fn announcements(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(String, Value)> {
    let activated = on(cx, handle, |window, _| {
        window.debug_a11y_tree_json().is_some()
    });
    if !activated {
        gpui_kit::VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
    }
    let json = on(cx, handle, |window, cx| {
        window.draw(cx).clear(cx);
        window
            .debug_a11y_tree_json()
            .expect("a tree was sent to assistive technology")
    });
    let tree: Value = serde_json::from_str(&json).expect("the tree is JSON");
    let mut found: Vec<(String, Value)> = tree["nodes"]
        .as_object()
        .expect("the tree has nodes")
        .values()
        .filter(|node| {
            node["element_id"]
                .as_str()
                .is_some_and(|id| id.contains("fluent-announcement"))
        })
        .map(|node| {
            let id = node["accesskit_id"].as_str().unwrap_or_default();
            (id.to_string(), node["aria"].clone())
        })
        .collect();
    found.sort_by_key(|(_, aria)| aria["label"].as_str().map(str::to_owned));
    found
}

/// Lets `duration` pass and returns what was announced meanwhile: the text of
/// each announcement node that came or changed its words since `before`, which
/// is when the platforms tell a screen reader. `before` is left as the last
/// frame has it.
pub fn announced_during(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    before: &mut Vec<(String, Value)>,
    duration: std::time::Duration,
) -> Vec<String> {
    let step = std::time::Duration::from_millis(10);
    let mut said = Vec::new();
    let mut left = duration;
    loop {
        let now = announcements(cx, handle);
        said.extend(
            now.iter()
                .filter(|node| !before.contains(node))
                .filter_map(|(_, aria)| aria["label"].as_str().map(str::to_owned)),
        );
        *before = now;
        if left.is_zero() {
            return said;
        }
        cx.executor().advance_clock(step.min(left));
        cx.run_until_parked();
        left = left.saturating_sub(step);
    }
}

/// How many nodes of the tree sent to assistive technology hold `text`.
pub fn nodes_with(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) -> usize {
    let nodes = announced(cx, handle);
    nodes
        .iter()
        .filter(|(_, aria)| aria.to_string().contains(text))
        .count()
}

/// Checks that `node` is announced as `role` and says `text`, in the label
/// Windows and Linux read out and in the value macOS does.
#[track_caller]
pub fn assert_announcement((_, aria): &(String, Value), role: &str, text: &str) {
    assert_eq!(aria["role"], role, "{aria}");
    assert_eq!(aria["label"], text, "{aria}");
    assert_eq!(aria["value"], text, "{aria}");
}

/// Every `Role::Status` node in the tree sent to assistive technology after an
/// ordinary draw (no forced `window.refresh()`).
///
/// Activates accessibility once if the window has not yet produced an a11y tree.
/// Foreground live-region announcements require an active window; call
/// [`activate`] on the window first when asserting non-empty announcements.
pub fn announced_statuses(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
) -> Vec<(String, String, Value)> {
    let activated = on(cx, handle, |window, _| {
        window.debug_a11y_tree_json().is_some()
    });
    if !activated {
        gpui_kit::VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
    }
    on(cx, handle, |window, cx| {
        window.draw(cx).clear(cx);
        statuses_in_last_frame(window)
    })
}

/// Checks that one `Role::Status` node exists and carries `expected` in both
/// `label` (Windows UIA Name) and `value` (macOS announcement), returning its
/// AccessKit node id so callers can verify stability across frames.
#[track_caller]
pub fn assert_single_status(
    statuses: &[(String, String, Value)],
    expected: Option<&str>,
) -> String {
    assert_eq!(statuses.len(), 1, "expected one Status node: {statuses:?}");
    let (id, _, aria) = &statuses[0];
    assert_eq!(aria["role"], "Status");
    match expected {
        Some(text) => {
            assert_eq!(aria["label"].as_str(), Some(text), "status label: {aria}");
            assert_eq!(aria["value"].as_str(), Some(text), "status value: {aria}");
        }
        None => {
            assert!(
                aria.get("label").is_none(),
                "expected silent status: {aria}"
            );
            assert!(
                aria.get("value").is_none(),
                "expected silent status: {aria}"
            );
        }
    }
    id.clone()
}

/// The owner of this multiselect applies two requests late and refuses a third.
/// Open first so the accessibility client joins an existing keyboard session.
pub fn check_controlled_toggle(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    selected: &std::cell::RefCell<Vec<gpui_kit::SharedString>>,
    key: &'static str,
    unselected: &str,
    chosen: &str,
    confirm: &str,
) {
    activate(cx, handle);
    let press = |cx: &mut TestAppContext, stroke: &str| {
        on(cx, handle, |window, cx| {
            window.press(stroke, cx);
            window.render_frame(cx);
        });
    };
    press(cx, "tab");
    press(cx, "down");
    on(cx, handle, |window, _| assert!(!window.is_a11y_active()));
    let id = assert_single_status(&announced_statuses(cx, handle), Some(unselected));

    // The first redraw still has the old selection. Only the owner can confirm it.
    press(cx, confirm);
    selected.borrow_mut().push(key.into());
    assert_eq!(
        assert_single_status(&announced_statuses(cx, handle), Some(chosen)),
        id
    );
    press(cx, confirm);
    selected.borrow_mut().clear();
    assert_eq!(
        assert_single_status(&announced_statuses(cx, handle), Some(unselected)),
        id
    );

    // Decline the next request, then change the selection after a pointer pick.
    press(cx, confirm);
    assert_single_status(&announced_statuses(cx, handle), None);
    on(cx, handle, |window, cx| {
        window.click(key, cx);
        window.render_frame(cx);
    });
    selected.borrow_mut().push(key.into());
    assert_single_status(&announced_statuses(cx, handle), None);
}

/// The area left for rows when a popup has scroll arrows.
pub fn list_viewport(window: &Window, listbox: &'static str) -> Bounds<Pixels> {
    let mut bounds = bounds_of(window, listbox);
    if let Some(up) = window
        .try_find("popup-scroll-up")
        .filter(|up| bounds.contains(&up.bounds().center()))
    {
        bounds.size.height = bounds.bottom() - up.bounds().bottom();
        bounds.origin.y = up.bounds().bottom();
    }
    if let Some(down) = window
        .try_find("popup-scroll-down")
        .filter(|down| bounds.contains(&down.bounds().center()))
    {
        bounds.size.height = down.bounds().top() - bounds.top();
    }
    bounds
}

#[track_caller]
pub fn assert_arrows(window: &Window, up: bool, down: bool) {
    assert_eq!(window.try_find("popup-scroll-up").is_some(), up, "up arrow");
    assert_eq!(
        window.try_find("popup-scroll-down").is_some(),
        down,
        "down arrow"
    );
}

/// Checks that the option `value` of the open list `listbox` has its keyboard
/// ring, and that the list, which clips what it scrolls, cuts none of it.
#[track_caller]
pub fn assert_option_ring_is_whole(
    window: &Window,
    listbox: &'static str,
    value: &str,
    context: &str,
    cx: &App,
) {
    let (width, color) = {
        let theme = cx.fluent();
        (theme.stroke.thick, theme.colors.stroke_focus_2)
    };
    let list = list_viewport(window, listbox);
    let ring = bounds_of(window, value.to_owned()).dilate(width);
    assert!(
        painted_boxes(window)
            .iter()
            .any(|painted| painted.border_color == color && painted.bounds == ring),
        "{context}: {value} has no ring"
    );
    assert!(
        ring.top() >= list.top() && ring.bottom() <= list.bottom(),
        "{context}: the list {list:?} cuts the ring {ring:?} of {value}"
    );
}

/// Checks that the open list `listbox` is scrolled to its start, with its
/// padding above `first`.
#[track_caller]
pub fn assert_list_at_start(
    window: &Window,
    listbox: &'static str,
    first: impl Into<ElementId>,
    context: &str,
    cx: &App,
) {
    assert_eq!(
        bounds_of(window, first).top() - list_viewport(window, listbox).top(),
        cx.fluent().spacing.horizontal.xs,
        "{context}: the padding above the first entry"
    );
}

/// Checks that the open list `listbox` is scrolled to its end, with its
/// padding below `last`.
#[track_caller]
pub fn assert_list_at_end(
    window: &Window,
    listbox: &'static str,
    last: impl Into<ElementId>,
    context: &str,
    cx: &App,
) {
    assert_eq!(
        list_viewport(window, listbox).bottom() - bounds_of(window, last).bottom(),
        cx.fluent().spacing.horizontal.xs,
        "{context}: the padding below the last entry"
    );
}

/// Exercise the four commands in order, across a leading and a second group
/// heading. Only one command fits between the strips.
pub fn check_grouped_arrows(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    viewport: &'static str,
    hover: bool,
) {
    on(cx, handle, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        let view = list_viewport(w, viewport);
        let first = bounds_of(w, "a");
        assert!(
            first.top() >= view.top() && first.bottom() <= view.bottom(),
            "{first:?} in {view:?}"
        );
        assert!(view.size.height < first.size.height * 2.);
    });
    for (arrow, ids) in [
        ("popup-scroll-down", ["b", "c", "d"]),
        ("popup-scroll-up", ["c", "b", "a"]),
    ] {
        for (i, id) in ids.into_iter().enumerate() {
            if hover {
                if i == 0 {
                    on(cx, handle, |w, cx| w.hover(arrow, cx));
                }
                cx.executor()
                    .advance_clock(std::time::Duration::from_millis(if i == 0 {
                        300
                    } else {
                        100
                    }));
                cx.run_until_parked();
            } else {
                on(cx, handle, |w, cx| w.click(arrow, cx));
            }
            on(cx, handle, |w, cx| {
                w.render_frame(cx);
                let view = list_viewport(w, viewport);
                let row = bounds_of(w, id);
                assert!(
                    row.top() >= view.top() && row.bottom() <= view.bottom(),
                    "{arrow} to {id}, hover {hover}, {row:?} in {view:?}"
                );
                if id != "d" {
                    assert_eq!(row.top() - view.top(), view.bottom() - row.bottom());
                } else {
                    assert_arrows(w, true, false);
                }
            });
        }
    }
}

/// Click the same screen position twice, even if the first click moved the arrow.
pub fn double_click_arrow(w: &mut Window, arrow: &'static str, cx: &mut App) {
    use gpui_kit::{MouseButton, test::TestEventExt as _};

    let start = bounds_of(w, arrow);
    let at = start.center();
    w.pointer_move(at, None, cx);
    for _ in 0..2 {
        w.pointer_down(at, MouseButton::Left, cx);
        w.pointer_up(at, MouseButton::Left, cx);
        w.render_frame(cx);
        assert_eq!(bounds_of(w, arrow), start);
    }
}

/// Keep the pointer over the same edge through the first two repeat ticks.
/// A small movement within the strip must not start another 300 ms delay.
pub fn check_edge_hover(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    arrow: &'static str,
    first_rows: [&'static str; 2],
    top: impl Fn(&Window, &App) -> Pixels,
) {
    use gpui_kit::test::TestEventExt as _;

    let start = on(cx, handle, |w, cx| {
        w.render_frame(cx);
        w.hover(arrow, cx);
        bounds_of(w, arrow)
    });
    for (delay, row) in [300, 100].into_iter().zip(first_rows) {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(delay));
        cx.run_until_parked();
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            assert_arrows(w, true, true);
            assert_eq!(bounds_of(w, arrow), start);
            assert!(painted_boxes(w).iter().any(|paint| paint.bounds == start
                && paint.has_background(cx.fluent().colors.neutral_background_1_hover)));
            assert_eq!(bounds_of(w, row).top(), top(w, cx), "{arrow} to {row}");
            w.pointer_move(start.center() + point(px(1.), px(0.)), None, cx);
        });
    }
    on(cx, handle, |w, cx| {
        w.pointer_move(Point::default(), None, cx)
    });
}
