//! The accessibility tree GPUI built for the last frame, read from the window.
//!
//! GPUI builds an AccessKit `TreeUpdate` each frame while assistive technology
//! is connected, and keeps the last one for `Window::debug_a11y_tree_json`
//! (`gpui-pre` 0.3.16 `src/window/a11y/debug.rs`). That dump is the whole tree:
//! every node, its children, and every property GPUI's setters write, including
//! the ones `ElementSnapshot` has no reader for (level, position in set, row and
//! column indices and counts, orientation, keyboard shortcut, the actions a node
//! supports, and which node holds the focus or the active descendant).
//!
//! It leaves out three things the `TreeUpdate` carries: the bounds, the
//! disabled flag, and whatever an element wrote through
//! `a11y_synthetic_children` beyond the properties above (Base's modal flag,
//! for one). The disabled flag is joined in from the observed elements
//! (`TestQueryExt::elements`), which do read it; see [`Tree::join_disabled`].

use std::collections::HashMap;

use gpui_fluent_ui::test::ElementSnapshot;
use serde_json::Value;

/// One node of the tree.
#[derive(Clone, Debug, Default)]
pub struct Node {
    /// The AccessKit node id, stable across frames while the element's id
    /// path is.
    pub id: u64,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// The last segment of the element id that made the node, as GPUI prints
    /// it (`Name("save")`). Debug builds only.
    pub element: Option<String>,
    /// The AccessKit role, as `Debug` prints it: `Button`, `CheckBox`, …
    pub role: String,
    pub actions: Vec<String>,
    pub label: Option<String>,
    pub description: Option<String>,
    pub value: Option<String>,
    pub placeholder: Option<String>,
    pub keyboard_shortcut: Option<String>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    /// `True`, `False` or `Mixed`.
    pub toggled: Option<String>,
    pub orientation: Option<String>,
    pub numeric_value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub level: Option<u64>,
    pub position: Option<u64>,
    pub set_size: Option<u64>,
    pub row_index: Option<u64>,
    pub column_index: Option<u64>,
    pub row_count: Option<u64>,
    pub column_count: Option<u64>,
    /// From the observed element that wrote this node: `Some(true)` when it
    /// reported the disabled flag, `Some(false)` when it reported none, `None`
    /// when no observed element could be matched to the node.
    pub disabled: Option<bool>,
}

impl Node {
    /// The name, trimmed, if it has one that is not blank.
    pub fn name(&self) -> Option<&str> {
        self.label
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
    }

    /// The words the node is, if it is static text: a label's value, which
    /// is where AccessKit reads a label's text from, or a heading's name.
    pub fn text(&self) -> Option<&str> {
        let text = match self.role.as_str() {
            "Label" => self.value.as_deref(),
            "Heading" => self.label.as_deref(),
            _ => None,
        };
        text.map(str::trim).filter(|text| !text.is_empty())
    }

    pub fn is(&self, role: &str) -> bool {
        self.role == role
    }

    pub fn is_any(&self, roles: &[&str]) -> bool {
        roles.contains(&self.role.as_str())
    }

    pub fn supports(&self, action: &str) -> bool {
        self.actions.iter().any(|supported| supported == action)
    }

    pub fn focusable(&self) -> bool {
        self.supports("Focus")
    }

    pub fn clickable(&self) -> bool {
        self.supports("Click")
    }

    /// The element id without its variant: `save` for `Name("save")`.
    pub fn element_id(&self) -> String {
        match &self.element {
            Some(element) => simplify_element_id(element),
            None => String::from("?"),
        }
    }

    /// What a failure names the node by: its role and its element id, which
    /// is what an exception line matches.
    pub fn key(&self) -> String {
        format!("{}@{}", self.role, self.element_id())
    }

    /// The key with the node's name, for a message a person reads.
    pub fn describe(&self) -> String {
        match &self.label {
            Some(label) => format!("{} {label:?}", self.key()),
            None => format!("{} (no name)", self.key()),
        }
    }
}

/// `Name("a/b")` is `a/b`, `Integer(3)` is `3`, `NamedInteger("row", 2)` is
/// `row#2`; anything else is left as GPUI printed it.
pub fn simplify_element_id(element: &str) -> String {
    if let Some(inner) = element
        .strip_prefix("Name(\"")
        .and_then(|rest| rest.strip_suffix("\")"))
    {
        return inner.to_string();
    }
    if let Some(inner) = element
        .strip_prefix("Integer(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return inner.to_string();
    }
    if let Some(inner) = element
        .strip_prefix("NamedInteger(\"")
        .and_then(|rest| rest.strip_suffix(')'))
        && let Some((name, index)) = inner.split_once("\", ")
    {
        return format!("{name}#{index}");
    }
    element.to_string()
}

/// The roles AccessKit names from the labels and images they hold when they
/// have no label of their own (`accesskit_consumer` 0.39.3
/// `src/node.rs:731-746`).
pub const NAMED_BY_CONTENT: &[&str] = &[
    "Button",
    "CheckBox",
    "DefaultButton",
    "Link",
    "MenuItem",
    "MenuItemCheckBox",
    "MenuItemRadio",
    "RadioButton",
];

/// The tree of one frame.
#[derive(Clone, Debug)]
pub struct Tree {
    pub nodes: Vec<Node>,
    pub root: usize,
    /// The node GPUI's keyboard focus is on, if the focused element has a node.
    pub focus: Option<usize>,
    /// The node a focused container named as its active descendant, which is
    /// what the platform is told is focused.
    pub active_descendant: Option<usize>,
    /// How many tab stops the frame registered.
    pub tab_stops: usize,
}

impl Tree {
    /// Parses `Window::debug_a11y_tree_json`.
    pub fn parse(json: &str) -> Tree {
        let value: Value = serde_json::from_str(json).expect("GPUI's tree dump is JSON");
        let entries = value["nodes"].as_object().expect("the dump has nodes");
        let index: HashMap<&str, usize> = entries
            .keys()
            .enumerate()
            .map(|(index, key)| (key.as_str(), index))
            .collect();
        let mut nodes: Vec<Node> = entries
            .values()
            .map(|entry| {
                let aria = &entry["aria"];
                let text = |key: &str| aria[key].as_str().map(str::to_string);
                let number = |key: &str| aria[key].as_f64();
                let count = |key: &str| aria[key].as_u64();
                Node {
                    id: entry["accesskit_id"]
                        .as_str()
                        .and_then(|id| id.parse().ok())
                        .unwrap_or_default(),
                    parent: None,
                    children: entry["children"]
                        .as_array()
                        .map(|children| {
                            children
                                .iter()
                                .filter_map(|child| child.as_str())
                                .filter_map(|child| index.get(child).copied())
                                .collect()
                        })
                        .unwrap_or_default(),
                    element: entry["element_id"].as_str().map(str::to_string),
                    role: text("role").unwrap_or_default(),
                    actions: aria["on_action"]
                        .as_array()
                        .map(|actions| {
                            actions
                                .iter()
                                .filter_map(|action| action.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default(),
                    label: text("label"),
                    description: text("description"),
                    value: text("value"),
                    placeholder: text("placeholder"),
                    keyboard_shortcut: text("keyboard_shortcut"),
                    selected: aria["selected"].as_bool(),
                    expanded: aria["expanded"].as_bool(),
                    toggled: text("toggled"),
                    orientation: text("orientation"),
                    numeric_value: number("numeric_value"),
                    min: number("min_numeric_value"),
                    max: number("max_numeric_value"),
                    step: number("numeric_value_step"),
                    level: count("level"),
                    position: count("position_in_set"),
                    set_size: count("size_of_set"),
                    row_index: count("row_index"),
                    column_index: count("column_index"),
                    row_count: count("row_count"),
                    column_count: count("column_count"),
                    disabled: None,
                }
            })
            .collect();
        for parent in 0..nodes.len() {
            for child in nodes[parent].children.clone() {
                nodes[child].parent = Some(parent);
            }
        }
        let key = |name: &str| value[name].as_str().and_then(|key| index.get(key).copied());
        Tree {
            root: key("root").expect("the dump names its root"),
            focus: key("gpui_focus"),
            active_descendant: key("active_descendant_focus"),
            tab_stops: value["frame"]["tab_stop_count"].as_u64().unwrap_or(0) as usize,
            nodes,
        }
    }

    /// Fills in [`Node::disabled`] from the elements the frame observed.
    ///
    /// The dump has no disabled flag and no full element path, and an
    /// observed element has no node id, so a node is matched to the observed
    /// elements whose id ends in the node's, with the node's role and name.
    /// Where that leaves more than one and they disagree, the ones whose path
    /// holds the element ids of the node's ancestors in the tree, in order,
    /// are kept. A node no observed element matches stays `None`.
    pub fn join_disabled(&mut self, observed: &[ElementSnapshot]) {
        let index = observed_by_leaf(observed);
        for node in 0..self.nodes.len() {
            self.join_node(node, &index);
        }
    }

    /// [`Self::join_disabled`] for one node.
    pub fn join_disabled_of(&mut self, node: usize, observed: &[ElementSnapshot]) {
        let index = observed_by_leaf(observed);
        self.join_node(node, &index);
    }

    fn join_node(&mut self, index: usize, by_leaf: &ByLeaf<'_>) {
        let node = &self.nodes[index];
        let Some(element) = node.element.clone() else {
            return;
        };
        let Some(candidates) = by_leaf.get(&(element, node.role.clone())) else {
            return;
        };
        let named: Vec<&ElementSnapshot> = candidates
            .iter()
            .copied()
            .filter(|candidate| candidate.label() == node.label.as_deref())
            .collect();
        let verdict = |elements: &[&ElementSnapshot]| -> Option<bool> {
            let first = elements.first()?.disabled() == Some(true);
            elements
                .iter()
                .all(|element| (element.disabled() == Some(true)) == first)
                .then_some(first)
        };
        let disabled = verdict(&named).or_else(|| {
            let ancestors = self.ancestor_elements(index);
            let placed: Vec<&ElementSnapshot> = named
                .iter()
                .copied()
                .filter(|candidate| holds_in_order(candidate, &ancestors))
                .collect();
            verdict(&placed)
        });
        self.nodes[index].disabled = disabled;
    }

    /// The element ids of a node's ancestors, outermost first.
    fn ancestor_elements(&self, index: usize) -> Vec<String> {
        let mut ids: Vec<String> = self
            .ancestors(index)
            .filter_map(|ancestor| self.nodes[ancestor].element.clone())
            .collect();
        ids.reverse();
        ids
    }

    /// The name the platforms are given for the node: its own, or, for the
    /// roles AccessKit names from what they hold, the text of the labels and
    /// the names of the images in it.
    ///
    /// This is `accesskit_consumer` 0.39.3 `src/node.rs:722-805`: a button, a
    /// check box, a link, a menu item or a radio with no label of its own is
    /// labelled by its `Label` and `Image` descendants, looked for through
    /// generic containers and nothing else, a label giving its value and an
    /// image its label.
    pub fn name_of(&self, index: usize) -> Option<String> {
        let node = &self.nodes[index];
        if let Some(name) = node.name() {
            return Some(name.to_string());
        }
        if !node.is_any(NAMED_BY_CONTENT) {
            return None;
        }
        let parts: Vec<&str> = self
            .items(index, &["GenericContainer"])
            .into_iter()
            .filter_map(|item| {
                let item = &self.nodes[item];
                match item.role.as_str() {
                    "Label" => item.value.as_deref(),
                    "Image" => item.label.as_deref(),
                    _ => None,
                }
            })
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    /// The node's ancestors, nearest first, not counting the node.
    pub fn ancestors(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.nodes[index].parent, |&node| self.nodes[node].parent)
    }

    /// Whether `ancestor` is `node` or contains it.
    pub fn contains(&self, ancestor: usize, node: usize) -> bool {
        ancestor == node || self.ancestors(node).any(|each| each == ancestor)
    }

    /// Every node below `index`, depth first, in tree order.
    pub fn descendants(&self, index: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack: Vec<usize> = self.nodes[index].children.iter().rev().copied().collect();
        while let Some(node) = stack.pop() {
            out.push(node);
            stack.extend(self.nodes[node].children.iter().rev().copied());
        }
        out
    }

    /// Every node in tree order, the root first.
    pub fn in_order(&self) -> Vec<usize> {
        let mut out = vec![self.root];
        out.extend(self.descendants(self.root));
        out
    }

    pub fn by_id(&self, id: u64) -> Option<usize> {
        self.nodes.iter().position(|node| node.id == id)
    }

    /// The nearest ancestor whose role is not one of `transparent`.
    pub fn container(&self, index: usize, transparent: &[&str]) -> Option<usize> {
        self.ancestors(index)
            .find(|&ancestor| !self.nodes[ancestor].is_any(transparent))
    }

    /// The nodes below `index` that are reached through `transparent` nodes
    /// only: the container's own items.
    pub fn items(&self, index: usize, transparent: &[&str]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack: Vec<usize> = self.nodes[index].children.iter().rev().copied().collect();
        while let Some(node) = stack.pop() {
            out.push(node);
            if self.nodes[node].is_any(transparent) {
                stack.extend(self.nodes[node].children.iter().rev().copied());
            }
        }
        out
    }

    /// The tree as text, one node a line, indented by depth: the format the
    /// platform dumps in `tools/a11y-audit/` write too, so they can be diffed.
    pub fn dump(&self) -> String {
        let mut out = String::new();
        self.dump_node(self.root, 0, &mut out);
        out
    }

    fn dump_node(&self, index: usize, depth: usize, out: &mut String) {
        let node = &self.nodes[index];
        out.push_str(&"  ".repeat(depth));
        out.push_str(&node.role);
        if let Some(label) = &node.label {
            out.push_str(&format!(" {label:?}"));
        }
        let mut facts: Vec<String> = Vec::new();
        if let Some(text) = &node.description {
            facts.push(format!("description={text:?}"));
        }
        if let Some(text) = &node.value {
            facts.push(format!("value={text:?}"));
        }
        if let Some(text) = &node.placeholder {
            facts.push(format!("placeholder={text:?}"));
        }
        if let Some(text) = &node.keyboard_shortcut {
            facts.push(format!("shortcut={text:?}"));
        }
        if let Some(toggled) = &node.toggled {
            facts.push(format!("toggled={toggled}"));
        }
        if let Some(selected) = node.selected {
            facts.push(format!("selected={selected}"));
        }
        if let Some(expanded) = node.expanded {
            facts.push(format!("expanded={expanded}"));
        }
        if node.disabled == Some(true) {
            facts.push("disabled".into());
        }
        if let Some(value) = node.numeric_value {
            facts.push(format!("numeric={value}"));
        }
        if let Some(value) = node.min {
            facts.push(format!("min={value}"));
        }
        if let Some(value) = node.max {
            facts.push(format!("max={value}"));
        }
        if let Some(value) = node.step {
            facts.push(format!("step={value}"));
        }
        if let Some(value) = &node.orientation {
            facts.push(format!("orientation={value}"));
        }
        if let Some(value) = node.level {
            facts.push(format!("level={value}"));
        }
        match (node.position, node.set_size) {
            (Some(position), Some(size)) => facts.push(format!("position={position}/{size}")),
            (Some(position), None) => facts.push(format!("position={position}/?")),
            (None, Some(size)) => facts.push(format!("position=?/{size}")),
            (None, None) => {}
        }
        if let Some(value) = node.row_index {
            facts.push(format!("row={value}"));
        }
        if let Some(value) = node.column_index {
            facts.push(format!("column={value}"));
        }
        if let Some(value) = node.row_count {
            facts.push(format!("rows={value}"));
        }
        if let Some(value) = node.column_count {
            facts.push(format!("columns={value}"));
        }
        if !node.actions.is_empty() {
            facts.push(format!("actions={}", node.actions.join(",")));
        }
        if self.focus == Some(index) {
            facts.push("FOCUSED".into());
        }
        if self.active_descendant == Some(index) {
            facts.push("ACTIVE-DESCENDANT".into());
        }
        if !facts.is_empty() {
            out.push_str(" [");
            out.push_str(&facts.join(" "));
            out.push(']');
        }
        out.push_str(&format!("  <{}>\n", node.element_id()));
        for &child in &node.children {
            self.dump_node(child, depth + 1, out);
        }
    }
}

/// The observed elements by the last segment of their id and their role.
type ByLeaf<'a> = HashMap<(String, String), Vec<&'a ElementSnapshot>>;

fn observed_by_leaf(observed: &[ElementSnapshot]) -> ByLeaf<'_> {
    let mut by_leaf: ByLeaf<'_> = HashMap::new();
    for element in observed {
        let (Some(role), Some(leaf)) = (element.role(), element.path().last()) else {
            continue;
        };
        by_leaf
            .entry((format!("{leaf:?}"), format!("{role:?}")))
            .or_default()
            .push(element);
    }
    by_leaf
}

/// Whether the element's path holds `ancestors` in order.
fn holds_in_order(element: &ElementSnapshot, ancestors: &[String]) -> bool {
    let mut path = element.path().iter().map(|id| format!("{id:?}"));
    ancestors
        .iter()
        .all(|ancestor| path.any(|segment| &segment == ancestor))
}
