//! The Fluent UI React v9 ground truth in `reference/`.
//!
//! Two things live there. The **contract** is checked in: one manifest of
//! computed geometry and colours per component, which is what a test asserts
//! against. `captures/` is git-ignored and regenerable (`cd reference && node
//! capture.mjs`) and holds one PNG per case, theme and scale; it is what a
//! person looks at. Every function that needs a capture returns `None` when
//! the captures have not been generated.
//!
//! # Finding a case
//!
//! A case name starts with its component's id (`switch/checked/medium/…`),
//! and `manifests/index.json` says which file holds each component: the four
//! Phase 0 components share `manifest.json`, and every Core component has
//! `manifests/<id>.json`. [`case`] resolves a name to its record wherever it
//! lives, and each file is read and parsed once per process.
//!
//! ```no_run
//! use fluent_snapshot::reference;
//! use fluent_theme::FluentAppearance;
//!
//! let case = reference::case(FluentAppearance::Light, "switch/checked/medium/label-after/rest")
//!     .expect("the case is in the contract");
//! assert_eq!(case.size().1, 36.);
//! let thumb = case.part("thumb").expect("a switch has a thumb");
//! assert_eq!(thumb.position, Some((29., 9.)));
//! assert_eq!(thumb.style["borderTopLeftRadius"], "10000px");
//! ```
//!
//! A record's `style`, `before`, `after` and `parts[*].style` are sparse in
//! the file: they hold only what differs from the file's `styleDefaults`.
//! Everything here returns them merged.
//!
//! The directory is `reference/` in this workspace, or wherever
//! `FLUENT_REFERENCE_DIR` points.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context as _, Result};
use fluent_theme::FluentAppearance;
use image::{Rgba, RgbaImage};
use serde_json::Value;

/// A computed style: CSS property name, in the manifest's camel case, to the
/// value `getComputedStyle` reported.
pub type Style = BTreeMap<String, String>;

/// The three themes every case is recorded in, in the contract's order.
pub const THEMES: [FluentAppearance; 3] = [
    FluentAppearance::Light,
    FluentAppearance::Dark,
    FluentAppearance::HighContrast,
];

/// The `reference/` directory.
pub fn root() -> PathBuf {
    match std::env::var_os("FLUENT_REFERENCE_DIR") {
        Some(directory) => PathBuf::from(directory),
        None => crate::workspace_root().join("reference"),
    }
}

/// The name `reference/` files a theme under.
pub fn theme_slug(theme: FluentAppearance) -> &'static str {
    match theme {
        FluentAppearance::Light => "light",
        FluentAppearance::Dark => "dark",
        FluentAppearance::HighContrast => "high-contrast",
        _ => unreachable!("unknown FluentAppearance: {theme:?}"),
    }
}

fn theme_index(theme: FluentAppearance) -> usize {
    match theme {
        FluentAppearance::Light => 0,
        FluentAppearance::Dark => 1,
        FluentAppearance::HighContrast => 2,
        _ => unreachable!("unknown FluentAppearance: {theme:?}"),
    }
}

/// Which part of the contract a component belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tier {
    /// Button, Input, Checkbox and Dialog: one manifest for the four.
    Phase0,
    /// One manifest per component.
    Core,
    /// The Advanced tier: one manifest per component, as Core.
    Advanced,
}

/// One component of the contract, as `manifests/index.json` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    id: String,
    name: String,
    tier: Tier,
    manifest: String,
    cases: String,
    measurements: String,
    case_count: usize,
}

impl Component {
    /// The first segment of every one of its case names: `spinbutton`.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The component's name as Fluent writes it: `SpinButton`.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tier(&self) -> Tier {
        self.tier
    }

    /// How many cases the component has in each theme.
    pub fn case_count(&self) -> usize {
        self.case_count
    }

    /// The manifest holding the component's cases, relative to `reference/`.
    pub fn manifest_path(&self) -> &str {
        &self.manifest
    }

    /// The generated document listing the component's canonical case names,
    /// relative to `reference/`: `cases/<id>.md`, or `CASES.md` for Phase 0.
    pub fn cases_path(&self) -> &str {
        &self.cases
    }

    /// The generated measurement tables, relative to `reference/`.
    pub fn measurements_path(&self) -> &str {
        &self.measurements
    }

    /// The component's manifest, parsed once per process.
    pub fn manifest(&self) -> &'static Manifest {
        manifest_at(&self.manifest)
    }

    /// The component's canonical case names, in the reference's order.
    ///
    /// Read from the manifest, which is what the capture writes the names
    /// into first; `cases/<id>.md` is generated from the same run.
    pub fn case_names(&self) -> Vec<&'static str> {
        let prefix = format!("{}/", self.id);
        self.manifest()
            .case_names(FluentAppearance::Light)
            .filter(|name| name.starts_with(&prefix))
            .collect()
    }
}

/// Every component the contract covers: Phase 0's four, then the Core tier,
/// then the Advanced tier, each in the reference's own order.
///
/// Panics if `manifests/index.json` is missing or malformed: it is checked
/// in, so its absence is a broken checkout rather than a case to handle.
pub fn components() -> &'static [Component] {
    static INDEX: OnceLock<Vec<Component>> = OnceLock::new();
    INDEX.get_or_init(|| {
        read_index().unwrap_or_else(|error| panic!("reference/manifests/index.json: {error:#}"))
    })
}

/// The component whose id is `id`.
pub fn component(id: &str) -> Option<&'static Component> {
    components().iter().find(|component| component.id == id)
}

/// The component a case belongs to: the one named by its first segment.
pub fn component_of(case: &str) -> Option<&'static Component> {
    component(case.split('/').next()?)
}

fn read_json(relative: &str) -> Result<Value> {
    let path = root().join(relative);
    let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parsing {}", path.display()))
}

fn read_index() -> Result<Vec<Component>> {
    let index = read_json("manifests/index.json")?;
    let text = |value: &Value, key: &str| -> Result<String> {
        value
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .with_context(|| format!("an entry has no `{key}`"))
    };
    let mut components = Vec::new();

    let phase0 = index.get("phase0").context("no `phase0`")?;
    let counts = phase0
        .get("components")
        .and_then(Value::as_object)
        .context("`phase0` has no `components`")?;
    for (id, count) in counts {
        components.push(Component {
            id: id.clone(),
            name: phase0_name(id),
            tier: Tier::Phase0,
            manifest: text(phase0, "manifest")?,
            cases: text(phase0, "cases")?,
            measurements: text(phase0, "measurements")?,
            case_count: count.as_u64().context("a case count is not a number")? as usize,
        });
    }
    for (key, tier) in [("components", Tier::Core), ("advanced", Tier::Advanced)] {
        for entry in index
            .get(key)
            .and_then(Value::as_array)
            .with_context(|| format!("no `{key}`"))?
        {
            components.push(Component {
                id: text(entry, "id")?,
                name: text(entry, "component")?,
                tier,
                manifest: text(entry, "manifest")?,
                cases: text(entry, "cases")?,
                measurements: text(entry, "measurements")?,
                case_count: entry
                    .get("caseCount")
                    .and_then(Value::as_u64)
                    .context("an entry has no `caseCount`")? as usize,
            });
        }
    }
    Ok(components)
}

/// The index lists Phase 0's components by id only.
fn phase0_name(id: &str) -> String {
    let mut name = id.to_string();
    if let Some(first) = name.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    name
}

/// One contract file: `manifest.json`, or a `manifests/<id>.json`.
#[derive(Debug)]
pub struct Manifest {
    path: String,
    value: Value,
    /// Each theme's case names, to their place in that theme's list.
    by_name: [HashMap<String, usize>; 3],
}

impl Manifest {
    fn read(relative: &str) -> Result<Self> {
        let value = read_json(relative)?;
        let by_name = THEMES.map(|theme| {
            let cases = value
                .pointer(&format!("/themes/{}", theme_slug(theme)))
                .and_then(Value::as_array);
            cases
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(index, record)| {
                    Some((record.get("case")?.as_str()?.to_string(), index))
                })
                .collect()
        });
        Ok(Self {
            path: relative.to_string(),
            value,
            by_name,
        })
    }

    /// The file, relative to `reference/`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The whole file, as written: for a key nothing here has a reader for.
    pub fn value(&self) -> &Value {
        &self.value
    }

    fn records(&self, theme: FluentAppearance) -> &[Value] {
        self.value
            .pointer(&format!("/themes/{}", theme_slug(theme)))
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// Every case name the file has for a theme, in page order.
    pub fn case_names(&self, theme: FluentAppearance) -> impl Iterator<Item = &str> {
        self.records(theme)
            .iter()
            .filter_map(|record| record.get("case")?.as_str())
    }

    /// One case's record.
    pub fn case(&'static self, theme: FluentAppearance, name: &str) -> Option<Case> {
        let index = *self.by_name[theme_index(theme)].get(name)?;
        Some(Case {
            manifest: self,
            record: self.records(theme).get(index)?,
        })
    }

    /// How the capture laid text out: `fractional-advances` for every file
    /// of the contract. See "Text layout" in `reference/README.md`.
    pub fn text_layout(&self) -> Option<&str> {
        self.value.pointer("/textLayout/mode")?.as_str()
    }

    /// The component's motion record: the computed `transition-*` and
    /// `animation-*` properties of every case and part that has any
    /// (`computed`), the `@keyframes` they name (`keyframes`) and every
    /// `element.animate()` call the page made (`webAnimations`).
    ///
    /// `None` for Phase 0, which recorded no motion.
    pub fn motion(&self) -> Option<&Value> {
        self.value.get("motion").filter(|motion| !motion.is_null())
    }

    /// The computed transition and animation properties of one target of one
    /// case: `target` is `""` for the case element itself, `::before` or
    /// `::after` for its pseudo-elements, `parts.<name>` for a part, and
    /// `descendant <class>` for anything else the capture found animating.
    ///
    /// `None` when the target has no transition or animation in that case.
    pub fn motion_of(&self, case: &str, target: &str) -> Option<Style> {
        let groups = self.motion()?.get("computed")?.as_array()?;
        let group = groups.iter().find(|group| {
            group.get("target").and_then(Value::as_str).unwrap_or("") == target
                && group
                    .get("cases")
                    .and_then(Value::as_array)
                    .is_some_and(|cases| cases.iter().any(|listed| listed == case))
        })?;
        Some(
            group
                .as_object()?
                .iter()
                .filter_map(|(property, value)| {
                    Some((property.clone(), value.as_str()?.to_string()))
                })
                .collect(),
        )
    }

    /// The instant the component's animations were paused at for the
    /// capture, for a component that is nothing but animation: Spinner, and
    /// the indeterminate ProgressBar. `None` for every other component.
    pub fn frozen_at(&self) -> Option<Duration> {
        let milliseconds = self.value.pointer("/frozen/atMs")?.as_f64()?;
        Some(Duration::from_secs_f64(milliseconds / 1000.))
    }

    /// The whole `frozen` record: the instant, why it was chosen, and every
    /// paused animation with its duration, easing and progress.
    pub fn frozen(&self) -> Option<&Value> {
        self.value.get("frozen").filter(|frozen| !frozen.is_null())
    }

    /// The defaults at `pointer` with `sparse` laid over them.
    fn merged(&self, pointer: &str, sparse: Option<&Value>) -> Style {
        let mut style = Style::new();
        for layer in [self.value.pointer(pointer), sparse] {
            let Some(properties) = layer.and_then(Value::as_object) else {
                continue;
            };
            for (property, value) in properties {
                if let Some(value) = value.as_str() {
                    style.insert(property.clone(), value.to_string());
                }
            }
        }
        style
    }
}

/// The contract file at `relative`, parsed once per process.
///
/// Panics if the file is missing or malformed, like [`components`].
fn manifest_at(relative: &str) -> &'static Manifest {
    static LOADED: Mutex<Vec<&'static Manifest>> = Mutex::new(Vec::new());
    let mut loaded = LOADED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = loaded.iter().find(|manifest| manifest.path == relative) {
        return found;
    }
    let manifest =
        Manifest::read(relative).unwrap_or_else(|error| panic!("reference/{relative}: {error:#}"));
    // Kept for the life of the process: a contract file is read once and
    // handed out by reference to every case that asks.
    let manifest: &'static Manifest = Box::leak(Box::new(manifest));
    loaded.push(manifest);
    manifest
}

/// `reference/manifest.json`, the Phase 0 contract, as written.
pub fn manifest() -> &'static Value {
    manifest_at("manifest.json").value()
}

/// The manifest holding a case: the one its component is filed in.
pub fn manifest_of(case: &str) -> Option<&'static Manifest> {
    Some(component_of(case)?.manifest())
}

/// One case's record in one theme, with its styles merged over the file's
/// defaults.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    manifest: &'static Manifest,
    record: &'static Value,
}

impl Case {
    /// The case's name.
    pub fn name(&self) -> &'static str {
        self.record
            .get("case")
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    /// The file the case is in.
    pub fn manifest(&self) -> &'static Manifest {
        self.manifest
    }

    /// The record as written, sparse styles and all: for a key nothing here
    /// has a reader for, such as `forcedPseudo`.
    pub fn record(&self) -> &'static Value {
        self.record
    }

    /// The width and height of the case element's border box, in CSS pixels.
    pub fn size(&self) -> (f32, f32) {
        self.record.get("box").and_then(size_of).unwrap_or_default()
    }

    /// How many CSS pixels of page the reference crop keeps around the case,
    /// for a state that paints outside the element's box: a focus ring, an
    /// overlay's shadow. Zero for most cases.
    pub fn pad(&self) -> f32 {
        self.record.get("pad").and_then(Value::as_f64).unwrap_or(0.) as f32
    }

    /// The case element's effective computed style.
    pub fn style(&self) -> Style {
        self.manifest
            .merged("/styleDefaults/style", self.record.get("style"))
    }

    /// The effective computed style of the case element's own `::before`.
    /// `None` when the case recorded none.
    pub fn before(&self) -> Option<Style> {
        let before = self.record.get("before")?;
        Some(self.manifest.merged("/styleDefaults/before", Some(before)))
    }

    /// The effective computed style of the case element's own `::after` —
    /// where Fluent draws a checkbox's focus ring and a field's focus
    /// underline. `None` when the case recorded none.
    pub fn after(&self) -> Option<Style> {
        let after = self.record.get("after")?;
        Some(self.manifest.merged("/styleDefaults/after", Some(after)))
    }

    /// The names of the parts the case recorded, in the record's order.
    pub fn part_names(&self) -> Vec<&'static str> {
        self.record
            .get("parts")
            .and_then(Value::as_object)
            .map(|parts| parts.keys().map(String::as_str).collect())
            .unwrap_or_default()
    }

    /// A named part of the case: `indicator`, `thumb`, `trigger`.
    pub fn part(&self, name: &str) -> Option<Part> {
        let record = self.record.get("parts")?.get(name)?;
        let rect = record.get("box")?;
        let coordinate = |key: &str| Some(rect.get(key)?.as_f64()? as f32);
        let pseudo = match record.get("pseudo").and_then(Value::as_str) {
            Some("::before") => Some(PseudoElement::Before),
            Some("::after") => Some(PseudoElement::After),
            _ => None,
        };
        Some(Part {
            name: name.to_string(),
            size: size_of(rect)?,
            position: coordinate("x").zip(coordinate("y")),
            pseudo,
            outside: record
                .get("outside")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            style: self
                .manifest
                .merged(&format!("/styleDefaults/parts/{name}"), record.get("style")),
        })
    }
}

/// Which of an element's two pseudo-elements a part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PseudoElement {
    Before,
    After,
}

/// A named part of a case: an element inside it, one of its descendants'
/// pseudo-elements, or — for an overlay — the trigger outside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    /// The width and height of the part's border box, in CSS pixels.
    ///
    /// A pseudo-element's box is the one it has before any `transform`: a
    /// radio's dot is recorded as 16×16 with `transform: scale(0.625)`.
    pub size: (f32, f32),
    /// Where the part's top-left corner is, relative to the case element's
    /// border box. Negative for a trigger above or left of its surface.
    ///
    /// `None` for a Phase 0 part, which recorded only a size, and for a
    /// pseudo-element in normal flow (an arrow's `::before`), which has no
    /// box of its own to ask the browser for.
    pub position: Option<(f32, f32)>,
    /// Which pseudo-element the part is, when it is one and not an element:
    /// the record's `"pseudo": "::after"`.
    pub pseudo: Option<PseudoElement>,
    /// Whether the part is outside the case element: an overlay's trigger.
    pub outside: bool,
    /// The part's effective computed style.
    pub style: Style,
}

impl Part {
    /// The part's box relative to the case element, when it has a position.
    pub fn rect(&self) -> Option<crate::Rect> {
        let (x, y) = self.position?;
        Some(crate::Rect::new(x, y, self.size.0, self.size.1))
    }
}

/// One case's record in one theme, from whichever file its component is in.
pub fn case(theme: FluentAppearance, name: &str) -> Option<Case> {
    manifest_of(name)?.case(theme, name)
}

/// Every Phase 0 case name for a theme, in page order.
pub fn cases(theme: FluentAppearance) -> Vec<String> {
    manifest_at("manifest.json")
        .case_names(theme)
        .map(str::to_string)
        .collect()
}

/// The width and height of a case's border box, in CSS pixels.
pub fn case_box(theme: FluentAppearance, case: &str) -> Option<(f32, f32)> {
    Some(self::case(theme, case)?.size())
}

/// How many CSS pixels of page the reference crop keeps around the case.
/// See [`Case::pad`].
pub fn case_pad(theme: FluentAppearance, case: &str) -> f32 {
    self::case(theme, case).map_or(0., |case| case.pad())
}

/// A case's effective computed style. See [`Case::style`].
pub fn case_style(theme: FluentAppearance, case: &str) -> Option<Style> {
    Some(self::case(theme, case)?.style())
}

/// The effective computed style of a case's `::after`. See [`Case::after`].
pub fn case_after(theme: FluentAppearance, case: &str) -> Option<Style> {
    self::case(theme, case)?.after()
}

/// The effective computed style of a case's `::before`. See
/// [`Case::before`].
pub fn case_before(theme: FluentAppearance, case: &str) -> Option<Style> {
    self::case(theme, case)?.before()
}

/// A named part of a case. See [`Case::part`].
pub fn part(theme: FluentAppearance, case: &str, part: &str) -> Option<Part> {
    self::case(theme, case)?.part(part)
}

/// The width and height of a named part of a case, in CSS pixels.
pub fn part_box(theme: FluentAppearance, case: &str, part: &str) -> Option<(f32, f32)> {
    Some(self::part(theme, case, part)?.size)
}

/// The effective computed style of a named part of a case.
pub fn part_style(theme: FluentAppearance, case: &str, part: &str) -> Option<Style> {
    Some(self::part(theme, case, part)?.style)
}

fn size_of(value: &Value) -> Option<(f32, f32)> {
    Some((
        value.get("width")?.as_f64()? as f32,
        value.get("height")?.as_f64()? as f32,
    ))
}

/// The reference PNG for a case, if the captures have been generated.
///
/// `dpr` is the device pixel ratio the PNG was rendered at: 1 or 2.
pub fn png(theme: FluentAppearance, dpr: u32, case: &str) -> Option<PathBuf> {
    let path = root()
        .join("captures")
        .join(theme_slug(theme))
        .join(format!("{dpr}x"))
        .join(format!("{}.png", case.replace('/', "__")));
    path.is_file().then_some(path)
}

/// A reference PNG, and where the control is inside it.
#[derive(Clone, Debug)]
pub struct Reference {
    /// The PNG, in device pixels.
    pub image: RgbaImage,
    /// Device pixels per CSS pixel.
    pub scale: f32,
    /// Where the case element's top-left corner is inside the image, in CSS
    /// pixels: the case's padding, plus the fraction the crop grew by. An
    /// overlay's crop also takes in its trigger, so the element can be well
    /// inside it.
    ///
    /// The fraction matters. The reference page lays cases out in a wrapping
    /// row, so many controls sit at a fractional x, and their vertical edges
    /// are then spread over two pixel columns in the PNG. Such a capture has
    /// no crisp left or right border to compare; see [`Reference::is_aligned`].
    pub origin: (f32, f32),
    /// The control's border box, in CSS pixels, from the manifest.
    pub size: (f32, f32),
}

impl Reference {
    /// The part of the image covering the control and `padding` CSS pixels
    /// around it, starting at the device pixel nearest the control's corner.
    /// See [`Capture::specimen`](crate::Capture::specimen).
    pub fn specimen(&self, padding: f32) -> RgbaImage {
        crate::specimen_region(&self.image, self.origin, self.size, self.scale, padding)
    }

    /// The pixel at a point given in CSS pixels from the control's top-left
    /// corner, or `None` outside the image. See
    /// [`Capture::pixel`](crate::Capture::pixel).
    pub fn pixel(&self, x: f32, y: f32) -> Option<Rgba<u8>> {
        let column = ((self.origin.0 + x) * self.scale).floor();
        let row = ((self.origin.1 + y) * self.scale).floor();
        if column < 0. || row < 0. {
            return None;
        }
        self.image
            .get_pixel_checked(column as u32, row as u32)
            .copied()
    }

    /// The image as a [`View`](crate::View): device pixels addressed from the
    /// control's top-left corner, rounded to the nearest pixel when the
    /// control sat between two. See [`Capture::view`](crate::Capture::view).
    pub fn view(&self) -> crate::View<'_> {
        let device = |css: f32| (css * self.scale).round() as i64;
        crate::View::new(&self.image, device(self.origin.0), device(self.origin.1))
    }

    /// Whether the control sat on whole device pixels when it was captured,
    /// so its edges are as crisp in the PNG as in a GPUI capture.
    pub fn is_aligned(&self) -> bool {
        let whole = |value: f32| ((value * self.scale).fract()).abs() < 1e-3;
        whole(self.origin.0) && whole(self.origin.1)
    }
}

/// Loads the reference PNG for a case, with the control's position in it.
///
/// `None` when the captures have not been generated, or have no such case.
pub fn load(theme: FluentAppearance, dpr: u32, case: &str) -> Option<Reference> {
    let record = self::case(theme, case)?;
    let image = image::open(png(theme, dpr, case)?).ok()?.to_rgba8();
    // The per-run record sits beside the PNGs and has the exact inset. The
    // checked-in manifest has only the padding, which is the inset whenever
    // the control was on whole pixels and its crop took in nothing else.
    let origin = png_inset(theme, dpr, case).unwrap_or((record.pad(), record.pad()));
    Some(Reference {
        image,
        scale: dpr as f32,
        origin,
        size: record.size(),
    })
}

/// Where a case's element is inside its PNG, from the per-run record: one
/// file per theme and scale for Phase 0, and one per component as well for
/// the Core tier. Each file is parsed once per process.
fn png_inset(theme: FluentAppearance, dpr: u32, case: &str) -> Option<(f32, f32)> {
    type Insets = HashMap<String, (f32, f32)>;
    static LOADED: Mutex<Vec<(PathBuf, Option<&'static Insets>)>> = Mutex::new(Vec::new());

    let component = component_of(case)?;
    let directory = root().join("captures").join(theme_slug(theme));
    let path = match component.tier {
        Tier::Phase0 => directory.join(format!("manifest-{dpr}x.json")),
        Tier::Core | Tier::Advanced => directory
            .join("manifests")
            .join(format!("{}-{dpr}x.json", component.id)),
    };

    let mut loaded = LOADED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let insets = match loaded.iter().find(|(known, _)| *known == path) {
        Some((_, insets)) => *insets,
        None => {
            let read = || -> Option<Insets> {
                let run: Value = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
                Some(
                    run.get("cases")?
                        .as_array()?
                        .iter()
                        .filter_map(|record| {
                            let inset = record.get("pngInset")?;
                            Some((
                                record.get("case")?.as_str()?.to_string(),
                                (
                                    inset.get("left")?.as_f64()? as f32,
                                    inset.get("top")?.as_f64()? as f32,
                                ),
                            ))
                        })
                        .collect(),
                )
            };
            let insets = read().map(|insets| &*Box::leak(Box::new(insets)));
            loaded.push((path, insets));
            insets
        }
    };
    insets?.get(case).copied()
}

/// Parses a computed CSS colour — `rgb(r, g, b)` or `rgba(r, g, b, a)` — into
/// straight RGBA, with alpha scaled to 0–255.
pub fn parse_color(css: &str) -> Option<Rgba<u8>> {
    let inner = css
        .trim()
        .strip_prefix("rgba(")
        .or_else(|| css.trim().strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let mut parts = inner.split(',').map(str::trim);
    let mut channel = || parts.next()?.parse::<f32>().ok();
    let (r, g, b) = (channel()?, channel()?, channel()?);
    let alpha = match parts.next() {
        Some(alpha) => alpha.parse::<f32>().ok()?,
        None => 1.,
    };
    if parts.next().is_some() {
        return None;
    }
    let byte = |value: f32| value.round().clamp(0., 255.) as u8;
    Some(Rgba([byte(r), byte(g), byte(b), byte(alpha * 255.)]))
}

/// A CSS pixel length — `"12px"` — as a number.
pub fn parse_px(css: &str) -> Option<f32> {
    css.trim().strip_suffix("px")?.parse().ok()
}

/// One layer of a computed `box-shadow`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxShadow {
    pub color: Rgba<u8>,
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub inset: bool,
}

/// Parses a computed `box-shadow` — `none`, or comma-separated layers of
/// `<colour> <x> <y> <blur> <spread> [inset]`, which is the order
/// `getComputedStyle` always serializes them in. The first layer paints on
/// top.
///
/// Fluent draws a button's focus indicator as inset shadows, so this is where
/// the ring's colours and widths are.
pub fn parse_box_shadows(css: &str) -> Option<Vec<BoxShadow>> {
    let css = css.trim();
    if css == "none" {
        return Some(Vec::new());
    }
    // Layers are separated by the commas outside a colour's parentheses.
    let mut layers = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    for (index, character) in css.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                layers.push(&css[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    layers.push(&css[start..]);

    layers
        .into_iter()
        .map(|layer| {
            let layer = layer.trim();
            let (color, rest) = layer.split_at(layer.find(')')? + 1);
            let mut lengths = Vec::new();
            let mut inset = false;
            for word in rest.split_whitespace() {
                if word == "inset" {
                    inset = true;
                } else {
                    lengths.push(parse_px(word)?);
                }
            }
            let [x, y, blur, spread] = lengths[..] else {
                return None;
            };
            Some(BoxShadow {
                color: parse_color(color)?,
                x,
                y,
                blur,
                spread,
                inset,
            })
        })
        .collect()
}

/// The colour a style gives a property, parsed.
pub fn color(style: &Style, property: &str) -> Option<Rgba<u8>> {
    parse_color(style.get(property)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT: FluentAppearance = FluentAppearance::Light;

    #[test]
    fn colours_parse() {
        assert_eq!(
            parse_color("rgb(209, 209, 209)"),
            Some(Rgba([209, 209, 209, 255]))
        );
        assert_eq!(parse_color("rgba(0, 0, 0, 0)"), Some(Rgba([0, 0, 0, 0])));
        assert_eq!(
            parse_color("rgba(0, 0, 0, 0.12)"),
            Some(Rgba([0, 0, 0, 31]))
        );
        assert_eq!(parse_color("transparent"), None);
        assert_eq!(parse_color("rgb(1, 2)"), None);
        assert_eq!(parse_px("12px"), Some(12.));
        assert_eq!(parse_px("auto"), None);
    }

    #[test]
    fn box_shadows_parse_into_layers() {
        assert_eq!(parse_box_shadows("none"), Some(Vec::new()));
        let style = case_style(LIGHT, "button/primary/medium/focus").expect("the case exists");
        let shadows = parse_box_shadows(&style["boxShadow"]).expect("the shadow parses");
        assert_eq!(shadows.len(), 4);
        assert_eq!(
            shadows[0],
            BoxShadow {
                color: Rgba([0, 0, 0, 31]),
                x: 0.,
                y: 0.,
                blur: 2.,
                spread: 0.,
                inset: false,
            }
        );
        let rings: Vec<_> = shadows.iter().filter(|shadow| shadow.inset).collect();
        assert_eq!(rings.len(), 2);
        assert_eq!(
            (rings[0].color, rings[0].spread),
            (Rgba([0, 0, 0, 255]), 1.)
        );
        assert_eq!(
            (rings[1].color, rings[1].spread),
            (Rgba([255, 255, 255, 255]), 2.)
        );
        assert_eq!(parse_box_shadows("rgb(0, 0, 0) 0px 0px"), None);
    }

    #[test]
    fn the_manifest_gives_a_case_its_box() {
        assert_eq!(
            case_box(LIGHT, "button/secondary/medium/rest"),
            Some((96., 32.))
        );
        assert_eq!(case_box(LIGHT, "button/no-such/case"), None);
        assert_eq!(case_box(LIGHT, "no-such-component/case"), None);
        assert_eq!(cases(LIGHT).len(), 546);
    }

    #[test]
    fn a_sparse_style_is_laid_over_the_defaults() {
        let style = case_style(LIGHT, "button/secondary/medium/hover").expect("the case exists");
        // The case's own value...
        assert_eq!(style["backgroundColor"], "rgb(245, 245, 245)");
        // ...and one it leaves to the defaults.
        assert_eq!(style["borderTopWidth"], "1px");
        assert_eq!(
            color(&style, "borderTopColor"),
            Some(Rgba([199, 199, 199, 255]))
        );
    }

    #[test]
    fn parts_and_pseudo_elements_merge_their_own_defaults() {
        let case = "checkbox/checked/medium/label-after/focus";
        assert_eq!(part_box(LIGHT, case, "indicator"), Some((16., 16.)));
        let indicator = part_style(LIGHT, case, "indicator").expect("the part exists");
        assert_eq!(
            color(&indicator, "backgroundColor"),
            Some(Rgba([15, 108, 189, 255]))
        );
        let ring = case_after(LIGHT, case).expect("the focus case records ::after");
        assert_eq!(ring["borderTopWidth"], "2px");
        assert_eq!(ring["position"], "absolute");
        assert_eq!(case_pad(LIGHT, case), 6.);
        assert_eq!(case_pad(LIGHT, "button/secondary/medium/rest"), 0.);
        assert!(case_after(LIGHT, "button/secondary/medium/rest").is_none());
        // A Phase 0 part recorded a size and no position.
        let part = part(LIGHT, case, "indicator").expect("the part exists");
        assert_eq!(part.position, None);
        assert!(part.pseudo.is_none() && !part.outside);
    }

    #[test]
    fn the_index_lists_every_component_with_its_own_cases() {
        let ids: Vec<&str> = components().iter().map(Component::id).collect();
        assert_eq!(&ids[..4], ["button", "input", "checkbox", "dialog"]);
        assert_eq!(
            ids.len(),
            58,
            "four Phase 0 components, 21 Core ones and 33 Advanced ones"
        );
        assert!(ids.contains(&"spinbutton") && ids.contains(&"progressbar"));
        let datagrid = component("datagrid").expect("datagrid is listed");
        assert_eq!(
            (datagrid.tier(), datagrid.name(), datagrid.manifest_path()),
            (Tier::Advanced, "DataGrid", "manifests/datagrid.json")
        );

        let mut total = 0;
        for component in components() {
            let names = component.case_names();
            assert_eq!(names.len(), component.case_count(), "{}", component.id());
            let prefix = format!("{}/", component.id());
            assert!(names.iter().all(|name| name.starts_with(&prefix)));
            // Every theme of the file has the same cases in the same order.
            for theme in THEMES {
                let listed: Vec<&str> = component
                    .manifest()
                    .case_names(theme)
                    .filter(|name| name.starts_with(&prefix))
                    .collect();
                assert_eq!(listed, names, "{} in {theme:?}", component.id());
            }
            assert_eq!(
                component.manifest().text_layout(),
                Some("fractional-advances"),
                "{} was not measured with the font's own advances",
                component.id()
            );
            total += names.len();
        }
        assert_eq!(total, 3060 + 4840, "Phase 0 and Core, then Advanced");

        let button = component("button").expect("button is listed");
        assert_eq!(
            (button.tier(), button.name(), button.manifest_path()),
            (Tier::Phase0, "Button", "manifest.json")
        );
        assert_eq!(button.cases_path(), "CASES.md");
        let spin = component_of("spinbutton/outline/small/rest").expect("spinbutton is listed");
        assert_eq!(
            (spin.tier(), spin.name(), spin.manifest_path()),
            (Tier::Core, "SpinButton", "manifests/spinbutton.json")
        );
        assert_eq!(spin.cases_path(), "cases/spinbutton.md");
        assert_eq!(spin.measurements_path(), "measurements/spinbutton.md");
        assert!(component_of("no-such/case").is_none());
    }

    #[test]
    fn a_core_case_resolves_to_its_own_file_and_its_own_defaults() {
        let name = "switch/checked/medium/label-after/rest";
        let case = case(LIGHT, name).expect("the case is in manifests/switch.json");
        assert_eq!(case.name(), name);
        assert_eq!(case.manifest().path(), "manifests/switch.json");
        assert_eq!(case.size().1, 36.);
        assert_eq!(case.pad(), 0.);
        // From the switch file's own defaults, which the Phase 0 file's
        // defaults are not.
        assert_eq!(case.style()["display"], "inline-flex");
        assert_eq!(
            case.part_names(),
            ["indicator", "thumb", "label", "input"],
            "in the record's order"
        );

        // A Core part has a position relative to the case element.
        let thumb = case.part("thumb").expect("a switch has a thumb");
        assert_eq!(thumb.size, (18., 18.));
        assert_eq!(thumb.position, Some((29., 9.)));
        assert_eq!(thumb.rect(), Some(crate::Rect::new(29., 9., 18., 18.)));
        assert!(thumb.pseudo.is_none() && !thumb.outside);
        let indicator = case.part("indicator").expect("a switch has an indicator");
        assert_eq!(indicator.rect(), Some(crate::Rect::new(8., 8., 40., 20.)));
        assert_eq!(
            color(&indicator.style, "backgroundColor"),
            Some(Rgba([15, 108, 189, 255]))
        );
        assert!(case.part("no-such-part").is_none());
    }

    #[test]
    fn pseudo_and_outside_parts_say_so() {
        // A pseudo-element with a box of its own.
        let radio = case(LIGHT, "radio/checked/label-after/rest").expect("the case exists");
        let dot = radio.part("dot").expect("a checked radio has a dot");
        assert_eq!(
            (dot.pseudo, dot.outside),
            (Some(PseudoElement::After), false)
        );
        assert_eq!(dot.size, (16., 16.));
        assert!(dot.position.is_some());
        assert_eq!(dot.style["transform"], "matrix(0.625, 0, 0, 0.625, 0, 0)");

        // A pseudo-element in normal flow: a size and no position.
        let popover = case(LIGHT, "popover/default/medium/arrow/below").expect("the case exists");
        let shape = popover.part("arrowShape").expect("the arrow has a shape");
        assert_eq!(shape.pseudo, Some(PseudoElement::Before));
        assert_eq!((shape.position, shape.rect()), (None, None));

        // An overlay's trigger: outside the case element, here above it.
        let menu = case(LIGHT, "menu/basic/surface/open").expect("the case exists");
        let trigger = menu
            .part("trigger")
            .expect("an open menu records its trigger");
        assert!(trigger.outside && trigger.pseudo.is_none());
        assert_eq!(trigger.rect(), Some(crate::Rect::new(0., -32., 96., 32.)));
        // The crop is padded for the surface's shadow.
        assert_eq!(menu.pad(), 24.);
    }

    #[test]
    fn a_case_s_own_pseudo_elements_are_merged_too() {
        let spin =
            case(LIGHT, "spinbutton/outline/small/increment-hover").expect("the case exists");
        let before = spin
            .before()
            .expect("a spin button's strokes are its ::before");
        let after = spin.after().expect("its focus underline is its ::after");
        // The record's own values...
        assert_eq!(before["borderBottomColor"], "rgb(87, 87, 87)");
        assert_eq!(after["borderBottomColor"], "rgb(15, 108, 189)");
        // ...over the file's defaults for each pseudo-element.
        assert_eq!(before["position"], "absolute");
        assert_eq!(after["position"], "absolute");
        assert_eq!(
            case_before(LIGHT, spin.name()).as_ref(),
            Some(&before),
            "the free function reads the same record"
        );
        assert!(case_before(LIGHT, "button/secondary/medium/rest").is_none());
    }

    #[test]
    fn motion_and_frozen_records_are_read_from_the_component_s_file() {
        // Phase 0 recorded neither.
        let button = component("button").expect("button is listed").manifest();
        assert!(button.motion().is_none() && button.frozen().is_none());
        assert_eq!(button.frozen_at(), None);

        let spinner = component("spinner").expect("spinner is listed").manifest();
        assert_eq!(spinner.frozen_at(), Some(Duration::from_millis(375)));
        let frozen = spinner.frozen().expect("the spinner was frozen");
        assert!(
            frozen["animations"]
                .as_array()
                .is_some_and(|all| !all.is_empty())
        );
        let progress = component("progressbar").expect("listed").manifest();
        assert_eq!(progress.frozen_at(), Some(Duration::from_millis(750)));
        // A component that is not frozen still has a motion record.
        let menu = component("menu").expect("menu is listed").manifest();
        assert_eq!(menu.frozen_at(), None);
        let motion = menu.motion().expect("the menu recorded its motion");
        assert!(
            motion["webAnimations"]
                .as_array()
                .is_some_and(|all| !all.is_empty())
        );

        let spin = component("spinbutton").expect("listed").manifest();
        let underline = spin
            .motion_of("spinbutton/outline/small/rest", "::after")
            .expect("the focus underline has a transition");
        assert_eq!(underline["transitionProperty"], "transform");
        assert_eq!(underline["transitionDuration"], "0.05s");
        assert!(
            spin.motion_of("spinbutton/outline/small/rest", "no-such")
                .is_none()
        );
    }

    #[test]
    fn png_paths_replace_the_separator() {
        // The captures are regenerable and git-ignored, so only the shape of a
        // path that does exist is asserted.
        if let Some(path) = png(
            FluentAppearance::HighContrast,
            2,
            "button/primary/medium/rest",
        ) {
            assert!(path.ends_with("captures/high-contrast/2x/button__primary__medium__rest.png"));
        }
        assert_eq!(png(LIGHT, 1, "button/no-such/case"), None);
        assert_eq!(png(LIGHT, 7, "button/primary/medium/rest"), None);
    }

    #[test]
    fn a_reference_png_knows_where_its_control_is() {
        // Only where the captures have been generated.
        let name = "menu/basic/surface/open";
        let Some(reference) = load(LIGHT, 1, name) else {
            return;
        };
        // The crop takes in the trigger above the surface and 24px of
        // padding, so the surface starts 24px in and 56px down.
        assert_eq!(reference.origin, (24., 56.));
        assert_eq!(reference.size, (138., 339.));
        assert!(reference.is_aligned());
        // A Phase 0 case, from the one per-run record the four share. The
        // first button of the page starts its row, on a whole pixel.
        let button = load(LIGHT, 2, "button/secondary/small/rest").expect("a Phase 0 capture");
        assert_eq!((button.origin, button.scale), ((0., 0.), 2.));
        assert_eq!(button.image.dimensions(), (128, 48));
    }
}
