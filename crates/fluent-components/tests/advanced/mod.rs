//! The measured reference of Nav, Tree and List, for their UI tests.
//!
//! `common::reference()` finds a component through the `components` list of
//! `reference/manifests/index.json`. These three are listed under `advanced`,
//! which it does not read, so their tests read their manifests here: the
//! same files, the light theme, the boxes only.

// Each test binary compiles this module and uses a different part of it.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use gpui_kit::{Bounds, Pixels, Size, point, px, size};
use serde_json::Value;

fn manifest(id: &str) -> &'static Value {
    static MANIFESTS: OnceLock<Mutex<HashMap<String, &'static Value>>> = OnceLock::new();
    let mut manifests = MANIFESTS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    manifests.entry(id.to_owned()).or_insert_with(|| {
        let path = format!(
            "{}/../../reference/manifests/{id}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("reading the reference file {path}: {error}"));
        let value = serde_json::from_str(&text)
            .unwrap_or_else(|error| panic!("parsing the reference file {path}: {error}"));
        Box::leak(Box::new(value))
    })
}

/// One measured case, such as `nav/medium/item/rest`.
pub struct Measured {
    name: String,
    case: &'static Value,
}

/// The case `name` as the light theme records it. Geometry does not vary by
/// theme.
pub fn measured(name: &str) -> Measured {
    let id = name.split('/').next().unwrap_or_default();
    let case = manifest(id)["themes"]["light"]
        .as_array()
        .expect("themes.light is a list of cases")
        .iter()
        .find(|case| case["case"] == name)
        .unwrap_or_else(|| panic!("the reference has no case `{name}`"));
    Measured {
        name: name.to_owned(),
        case,
    }
}

impl Measured {
    fn number(&self, measured: &Value, what: &str, key: &str) -> Pixels {
        let value = measured[key]
            .as_f64()
            .unwrap_or_else(|| panic!("`{}` has no {what} {key}", self.name));
        px(value as f32)
    }

    /// The case's rendered border box.
    pub fn size(&self) -> Size<Pixels> {
        let rendered = &self.case["box"];
        size(
            self.number(rendered, "box", "width"),
            self.number(rendered, "box", "height"),
        )
    }

    /// Where a named part is, from the case's top-left corner.
    pub fn part(&self, part: &str) -> Bounds<Pixels> {
        let rendered = &self.case["parts"][part]["box"];
        assert!(rendered.is_object(), "`{}` has no part `{part}`", self.name);
        Bounds::new(
            point(
                self.number(rendered, part, "x"),
                self.number(rendered, part, "y"),
            ),
            size(
                self.number(rendered, part, "width"),
                self.number(rendered, part, "height"),
            ),
        )
    }
}
