//! The rules a frame's tree is checked against, one function each.
//!
//! Each finding is a [`Violation`]: the rule's name, the node's key (its role
//! and element id, which is what an exception line names), and a message.
//! The rule names are the first column of `exceptions.txt`.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::tree::{Node, Tree};

/// One broken rule on one node.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    pub rule: &'static str,
    pub key: String,
    pub message: String,
}

impl Violation {
    pub fn new(rule: &'static str, node: &Node, message: impl Into<String>) -> Self {
        Self {
            rule,
            key: node.key(),
            message: format!("{}: {}", node.describe(), message.into()),
        }
    }
}

/// Roles whose node must carry a name: ARIA 1.2's "accessible name
/// required", plus navigation, which this project names so two landmarks can
/// be told apart.
pub const NAME_REQUIRED: &[&str] = &[
    "AlertDialog",
    "Button",
    "CheckBox",
    "ComboBox",
    "DateInput",
    "DateTimeInput",
    "Dialog",
    "EditableComboBox",
    "Grid",
    "Image",
    "Link",
    "ListBox",
    "ListBoxOption",
    "MenuItem",
    "MenuItemCheckBox",
    "MenuItemRadio",
    "Meter",
    "MultilineTextInput",
    "Navigation",
    "PasswordInput",
    "ProgressIndicator",
    "RadioButton",
    "RadioGroup",
    "ScrollBar",
    "SearchInput",
    "Slider",
    "SpinButton",
    "Switch",
    "Tab",
    "Table",
    "TextInput",
    "Tree",
    "TreeGrid",
    "TreeItem",
];

/// Roles a person operates: each must be reachable by Tab, itself or through
/// the one tab stop of the composite it belongs to.
pub const INTERACTIVE: &[&str] = &[
    "Button",
    "CheckBox",
    "ComboBox",
    "DateInput",
    "EditableComboBox",
    "Link",
    "MenuItem",
    "MenuItemCheckBox",
    "MenuItemRadio",
    "MultilineTextInput",
    "PasswordInput",
    "RadioButton",
    "SearchInput",
    "Slider",
    "SpinButton",
    "Switch",
    "Tab",
    "TextInput",
    "TreeItem",
    "ListBoxOption",
    "GridCell",
    "Cell",
    "Row",
    "ListItem",
];

/// Containers that are one tab stop for everything inside them: the arrow
/// keys move within.
pub const COMPOSITES: &[&str] = &[
    "Grid",
    "ListBox",
    "Menu",
    "MenuBar",
    "RadioGroup",
    "TabList",
    "Table",
    "Toolbar",
    "Tree",
    "TreeGrid",
    "List",
];

/// Roles that only group: looking for an item's container passes through
/// them.
const TRANSPARENT: &[&str] = &["GenericContainer", "Group", "RowGroup", "Unknown"];

/// What an item must sit in, and what a container must hold.
const OWNERSHIP: &[(&[&str], &[&str])] = &[
    (&["Tab"], &["TabList"]),
    (
        &["MenuItem", "MenuItemCheckBox", "MenuItemRadio"],
        &["Menu", "MenuBar"],
    ),
    (&["ListBoxOption"], &["ListBox"]),
    (&["TreeItem"], &["Tree"]),
    (&["Row"], &["Grid", "Table", "TreeGrid"]),
    (&["Cell", "GridCell", "ColumnHeader", "RowHeader"], &["Row"]),
    (&["ListItem"], &["List"]),
];

/// Rule 4: a node with a role that needs a name has one, and the name is a
/// name, not an element id or a stand-in.
pub fn names(tree: &Tree) -> Vec<Violation> {
    let mut out = Vec::new();
    for index in tree.in_order() {
        let node = &tree.nodes[index];
        if index == tree.root {
            continue;
        }
        let actionable = node.focusable() || node.clickable();
        let needs_name = node.is_any(NAME_REQUIRED);
        // The name the platforms are given, which for a button, a link and
        // their like may come from the text they hold.
        let name = tree.name_of(index);
        match name.as_deref() {
            None if needs_name => out.push(Violation::new(
                "name.missing",
                node,
                "this role needs a name and the node has none",
            )),
            None if actionable => out.push(Violation::new(
                "name.missing",
                node,
                "the node can be focused or clicked and has no name",
            )),
            None => {}
            // A heading's name is its text, which is content somebody wrote
            // and not a name somebody had to think of.
            Some(_) if node.text().is_some() => {}
            Some(name) => {
                if let Some(why) = not_a_name(name, node) {
                    out.push(Violation::new("name.placeholder", node, why));
                }
            }
        }
        if actionable && node.is_any(&["GenericContainer", "Unknown", "Group"]) {
            out.push(Violation::new(
                "role.missing",
                node,
                "the node can be focused or clicked but its role says nothing about what it does",
            ));
        }
        if let (Some(name), Some(description)) = (name.as_deref(), node.description.as_deref())
            && name == description.trim()
        {
            out.push(Violation::new(
                "name.repeated",
                node,
                "the description repeats the name, so it is announced twice",
            ));
        }
    }
    out
}

/// Roles that are one thing to a screen reader, which reads their name and
/// not what they hold: ARIA's "children presentational" roles, and the items
/// of a list, a tree and a grid.
const READ_BY_NAME: &[&str] = &[
    "Button",
    "Cell",
    "CheckBox",
    "ColumnHeader",
    "DefaultButton",
    "GridCell",
    "Image",
    "Link",
    "ListBoxOption",
    "ListItem",
    "MenuItem",
    "MenuItemCheckBox",
    "MenuItemRadio",
    "Meter",
    "ProgressIndicator",
    "RadioButton",
    "Row",
    "RowHeader",
    "ScrollBar",
    "Slider",
    "SpinButton",
    "Switch",
    "Tab",
    "TreeItem",
];

/// Rule 6: words are read once. A text in the tree does not say again the
/// name of a control it is inside: a button's visible label, read as content
/// too, is announced twice.
///
/// Only inside, and only a control. A region, a list or a dialog named by
/// the same words as a heading in it is ARIA's `aria-labelledby`, and a text
/// beside a control cannot be told from any other text of the page: this
/// tree holds nothing between a page and its controls.
pub fn repeated_text(tree: &Tree) -> Vec<Violation> {
    let mut out = Vec::new();
    for index in tree.in_order() {
        let node = &tree.nodes[index];
        let Some(text) = node.text() else {
            continue;
        };
        let around = tree.ancestors(index).find(|&ancestor| {
            let ancestor = &tree.nodes[ancestor];
            ancestor.is_any(READ_BY_NAME) && ancestor.name() == Some(text)
        });
        if let Some(control) = around {
            out.push(Violation::new(
                "text.repeated",
                node,
                format!(
                    "the text says again the name of {}, which it is inside, so the words are \
                     announced twice",
                    tree.nodes[control].describe()
                ),
            ));
        }
    }
    out
}

/// Why `name` is not a name a person can use, if it is not.
fn not_a_name(name: &str, node: &Node) -> Option<String> {
    let id = node.element_id();
    if name == id {
        return Some(format!("the name is the element id {id:?}"));
    }
    // An id-like string: lower-case segments joined by `/`, or a GPUI id
    // printed with its variant.
    let id_like = name.contains('/')
        && !name.contains(' ')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "/-_.".contains(c));
    if id_like || name.starts_with("Name(\"") || name.starts_with("NamedInteger(") {
        return Some(format!("the name {name:?} reads as an element id"));
    }
    if !name.chars().any(char::is_alphanumeric) {
        return Some(format!(
            "the name {name:?} has no letter or digit in it; a screen reader reads it as punctuation or skips it"
        ));
    }
    let lower = name.to_lowercase();
    for stand_in in ["todo", "fixme", "lorem ipsum", "placeholder", "untitled"] {
        if lower.contains(stand_in) {
            return Some(format!("the name {name:?} is a stand-in"));
        }
    }
    None
}

/// Rule 5: a decoration has no node. A node that names nothing, holds
/// nothing and does nothing is noise a screen reader still stops on.
pub fn decorations(tree: &Tree) -> Vec<Violation> {
    let mut out = Vec::new();
    for index in tree.in_order() {
        let node = &tree.nodes[index];
        if index == tree.root {
            continue;
        }
        if node.is("Unknown") {
            out.push(Violation::new(
                "decoration",
                node,
                "the node's role is Unknown",
            ));
            continue;
        }
        if node.is_any(&["Image", "GraphicsDocument", "Canvas"]) && node.name().is_none() {
            out.push(Violation::new(
                "decoration",
                node,
                "an unnamed image is decoration and should have no node",
            ));
            continue;
        }
        let empty = node.children.is_empty()
            && node.name().is_none()
            && node.value.is_none()
            && node.description.is_none()
            && node.actions.is_empty();
        if empty && node.is_any(&["GenericContainer", "Group", "Splitter", "Label"]) {
            out.push(Violation::new(
                "decoration",
                node,
                "the node has no name, no value, no children and no action",
            ));
        }
    }
    out
}

/// Rule 3: a control that has a state announces it both ways, and a value
/// comes with its range.
pub fn states(tree: &Tree) -> Vec<Violation> {
    let mut out = Vec::new();
    for index in tree.in_order() {
        let node = &tree.nodes[index];
        if node.is_any(&[
            "CheckBox",
            "Switch",
            "RadioButton",
            "MenuItemCheckBox",
            "MenuItemRadio",
        ]) && node.toggled.is_none()
        {
            out.push(Violation::new(
                "state.toggled",
                node,
                "the control is on or off and announces neither",
            ));
        }
        // ARIA's `aria-checked="mixed"`: a checkbox, a checkable menu item,
        // and the items that take `aria-checked` (option, tree item).
        if node.toggled.as_deref() == Some("Mixed")
            && !node.is_any(&["CheckBox", "MenuItemCheckBox", "TreeItem", "ListBoxOption"])
        {
            out.push(Violation::new(
                "state.toggled",
                node,
                "only a checkbox, a checkable menu item, an option or a tree item can be mixed",
            ));
        }
        if node.is("Tab") && node.selected.is_none() {
            out.push(Violation::new(
                "state.selected",
                node,
                "a tab announces whether it is the selected one",
            ));
        }
        if node.is("ListBoxOption") && node.selected.is_none() {
            out.push(Violation::new(
                "state.selected",
                node,
                "an option announces whether it is selected",
            ));
        }
        if node.is_any(&["ComboBox", "EditableComboBox"]) && node.expanded.is_none() {
            out.push(Violation::new(
                "state.expanded",
                node,
                "a combo box announces whether its list is open",
            ));
        }
        // A node that says whether it is open is offered to UI Automation
        // with ExpandCollapse in place of Invoke (accesskit_consumer 0.38.0
        // src/node.rs:644), so a screen reader opens it with the Expand
        // action, which GPUI does nothing for unless the element listens
        // (gpui 0.3.0 src/window.rs:8069).
        if node.expanded.is_some()
            && node.clickable()
            && !(node.supports("Expand") && node.supports("Collapse"))
        {
            out.push(Violation::new(
                "state.expand-action",
                node,
                "says whether it is open but takes no Expand or Collapse action; on Windows \
                 that is the only way UI Automation offers to open it",
            ));
        }
        if node.is_any(&["Slider", "SpinButton", "ScrollBar", "Meter"]) {
            if node.numeric_value.is_none() {
                out.push(Violation::new(
                    "state.value",
                    node,
                    "the control has a numeric value and announces none",
                ));
            }
            if node.min.is_none() || node.max.is_none() {
                out.push(Violation::new(
                    "state.range",
                    node,
                    "the control's minimum or maximum is not announced",
                ));
            }
        }
        if node.is("ProgressIndicator")
            && node.numeric_value.is_some()
            && (node.min.is_none() || node.max.is_none())
        {
            out.push(Violation::new(
                "state.range",
                node,
                "a determinate progress indicator announces its value without its range",
            ));
        }
        if let (Some(value), Some(min), Some(max)) = (node.numeric_value, node.min, node.max)
            && !(min <= value && value <= max)
        {
            out.push(Violation::new(
                "state.range",
                node,
                format!("the value {value} is outside {min}..{max}"),
            ));
        }
    }
    // Both ways within a set: where one item of a container announces
    // whether it is selected, its siblings of the same role do too.
    let mut groups: HashMap<(Option<usize>, &str), Vec<usize>> = HashMap::new();
    for index in tree.in_order() {
        let node = &tree.nodes[index];
        // A header row is not one of the rows a person selects.
        let header_row = node.is("Row")
            && tree
                .items(index, TRANSPARENT)
                .iter()
                .any(|&item| tree.nodes[item].is("ColumnHeader"));
        if !header_row
            && node.is_any(&[
                "TreeItem",
                "Row",
                "GridCell",
                "Cell",
                "ListItem",
                "ListBoxOption",
                "Tab",
            ])
        {
            groups
                .entry((tree.container(index, TRANSPARENT), node.role.as_str()))
                .or_default()
                .push(index);
        }
    }
    for items in groups.values() {
        let announcing = items
            .iter()
            .filter(|&&item| tree.nodes[item].selected.is_some())
            .count();
        if announcing > 0 && announcing < items.len() {
            for &item in items {
                if tree.nodes[item].selected.is_none() {
                    out.push(Violation::new(
                        "state.selected",
                        &tree.nodes[item],
                        "its siblings announce whether they are selected and it does not",
                    ));
                }
            }
        }
    }
    out
}

/// What a container's role promises: its items are in it, it holds items,
/// and their places in the set and in the grid add up.
pub fn structure(tree: &Tree) -> Vec<Violation> {
    let mut out = Vec::new();
    for index in tree.in_order() {
        let node = &tree.nodes[index];
        for (items, containers) in OWNERSHIP {
            if node.is_any(items) {
                let container = tree.container(index, TRANSPARENT);
                let held = container.is_some_and(|c| tree.nodes[c].is_any(containers));
                if !held {
                    let found = container
                        .map(|c| tree.nodes[c].role.clone())
                        .unwrap_or_else(|| "nothing".into());
                    out.push(Violation::new(
                        "structure.parent",
                        node,
                        format!(
                            "belongs in a {} and is in a {found}",
                            containers.join(" or ")
                        ),
                    ));
                }
            }
            if node.is_any(containers) {
                let holds = tree
                    .items(index, TRANSPARENT)
                    .iter()
                    .any(|&item| tree.nodes[item].is_any(items));
                // A row holds cells only where it is a grid's; a row's other
                // items are checked from the cell's side.
                if !holds && !(node.is("Row") && !items.contains(&"Cell")) {
                    out.push(Violation::new(
                        "structure.children",
                        node,
                        format!("holds no {}", items.join(" or ")),
                    ));
                }
            }
        }
        if node.is("TabList") {
            let tabs: Vec<usize> = tree
                .items(index, TRANSPARENT)
                .into_iter()
                .filter(|&item| tree.nodes[item].is("Tab"))
                .collect();
            let selected = tabs
                .iter()
                .filter(|&&tab| tree.nodes[tab].selected == Some(true))
                .count();
            if !tabs.is_empty() && selected != 1 {
                out.push(Violation::new(
                    "structure.selection",
                    node,
                    format!(
                        "{selected} of its {} tabs are selected; one should be",
                        tabs.len()
                    ),
                ));
            }
        }
        if node.is("RadioGroup") {
            let on = tree
                .items(index, TRANSPARENT)
                .into_iter()
                .filter(|&item| {
                    tree.nodes[item].is("RadioButton")
                        && tree.nodes[item].toggled.as_deref() == Some("True")
                })
                .count();
            if on > 1 {
                out.push(Violation::new(
                    "structure.selection",
                    node,
                    format!("{on} of its radios are on"),
                ));
            }
        }
        if node.is_any(&["Grid", "Table", "TreeGrid"]) {
            out.extend(grid(tree, index));
        }
        // AccessKit's level is zero-based (`accesskit` 0.25.2
        // `src/lib.rs:2293`) and the Windows adapter adds one
        // (`accesskit_windows` 0.35.3 `src/node.rs:695`), so a tree's top level
        // is level 0.
        if node.is_any(&["Tree", "TreeGrid"]) {
            let shallowest = tree
                .items(index, TRANSPARENT)
                .into_iter()
                .filter_map(|item| tree.nodes[item].level)
                .min();
            if let Some(level) = shallowest
                && level != 0
            {
                out.push(Violation::new(
                    "structure.level",
                    node,
                    format!(
                        "its top-level items are at level {level}: AccessKit counts from 0, so \
                         Windows announces level {}",
                        level + 1
                    ),
                ));
            }
        }
    }
    out.extend(positions(tree));
    out
}

/// Places in a set, as the platform adapters read them.
///
/// AccessKit's place in a set is zero-based, unlike ARIA's
/// (`accesskit` 0.25.2 `src/lib.rs:2309`), and the Windows and AT-SPI adapters
/// add one before they hand it on (`accesskit_windows` 0.35.3
/// `src/node.rs:682`, `accesskit_atspi_common` 0.21.2 `src/node.rs:395`). The
/// set's size is read from the nearest ancestor that gives one, never from the
/// item (`accesskit_consumer` 0.38.0 `src/node.rs:626`), so a size set on the
/// items alone reaches no platform, and an outer set's size is taken for an
/// inner set that gives none.
fn positions(tree: &Tree) -> Vec<Violation> {
    let mut out = Vec::new();
    // Items of one set: the same container, role and level.
    let mut sets: BTreeMap<(usize, String, u64), Vec<usize>> = BTreeMap::new();
    for index in tree.in_order() {
        let node = &tree.nodes[index];
        let Some(position) = node.position else {
            continue;
        };
        let container = tree
            .container(index, &["GenericContainer"])
            .unwrap_or(tree.root);
        let size = tree
            .ancestors(index)
            .find_map(|ancestor| tree.nodes[ancestor].set_size);
        match size {
            None => out.push(Violation::new(
                "structure.setsize",
                node,
                format!(
                    "the platforms read the set's size from the nearest ancestor that gives one, \
                     and none does (its container is a {}){}",
                    tree.nodes[container].role,
                    match node.set_size {
                        Some(own) => format!("; the item's own size, {own}, is never read"),
                        None => String::new(),
                    }
                ),
            )),
            Some(size) if position >= size => out.push(Violation::new(
                "structure.position",
                node,
                format!(
                    "place {position} is not inside a set of {size}: AccessKit counts from 0, \
                     so the platform announces place {} of {size}",
                    position + 1
                ),
            )),
            Some(_) => {}
        }
        if size.is_none()
            && let Some(own) = node.set_size
            && position >= own
        {
            out.push(Violation::new(
                "structure.position",
                node,
                format!(
                    "place {position} is not inside its own set of {own}: AccessKit counts from \
                     0, so the platform announces place {}",
                    position + 1
                ),
            ));
        }
        if let (Some(own), Some(size)) = (node.set_size, size)
            && own != size
        {
            out.push(Violation::new(
                "structure.setsize",
                node,
                format!("says its set has {own} items and its container says {size}"),
            ));
        }
        sets.entry((container, node.role.clone(), node.level.unwrap_or(0)))
            .or_default()
            .push(index);
    }
    // In a flat set every place is taken once. A tree's items of one level
    // are several sets, one per parent item, so their places repeat.
    for items in sets.values() {
        if tree.nodes[items[0]].level.is_some() {
            continue;
        }
        let first = items
            .iter()
            .filter_map(|&item| tree.nodes[item].position)
            .min()
            .unwrap_or_default();
        if first != 0 {
            out.push(Violation::new(
                "structure.position",
                &tree.nodes[items[0]],
                format!(
                    "the set's first place is {first}: AccessKit counts from 0, so the \
                     platform announces each place one too high"
                ),
            ));
        }
        let mut seen = HashSet::new();
        for &item in items {
            let node = &tree.nodes[item];
            let position = node.position.unwrap_or_default();
            if !seen.insert(position) {
                out.push(Violation::new(
                    "structure.position",
                    node,
                    format!("place {position} is taken twice in its set"),
                ));
            }
        }
    }
    out
}

/// A grid's rows and cells: indices taken once and inside the counts.
fn grid(tree: &Tree, index: usize) -> Vec<Violation> {
    let mut out = Vec::new();
    let node = &tree.nodes[index];
    let rows: Vec<usize> = tree
        .items(index, TRANSPARENT)
        .into_iter()
        .filter(|&item| tree.nodes[item].is("Row"))
        .collect();
    if let Some(count) = node.row_count
        && (rows.len() as u64) > count
    {
        out.push(Violation::new(
            "structure.grid",
            node,
            format!("says it has {count} rows and holds {}", rows.len()),
        ));
    }
    let mut seen_rows = HashSet::new();
    let mut first_column = u64::MAX;
    for &row in &rows {
        let row_node = &tree.nodes[row];
        if let Some(row_index) = row_node.row_index {
            if !seen_rows.insert(row_index) {
                out.push(Violation::new(
                    "structure.grid",
                    row_node,
                    format!("row index {row_index} is taken twice"),
                ));
            }
            if let Some(count) = node.row_count
                && row_index >= count
            {
                // AccessKit's indices are 0-based and its counts are counts.
                out.push(Violation::new(
                    "structure.grid",
                    row_node,
                    format!(
                        "row index {row_index} is past the grid's {count} rows (indices start at 0)"
                    ),
                ));
            }
        }
        let mut seen_columns = HashSet::new();
        for cell in tree.items(row, TRANSPARENT) {
            if let Some(column) = tree.nodes[cell].column_index {
                first_column = first_column.min(column);
            }
            let cell_node = &tree.nodes[cell];
            if !cell_node.is_any(&["Cell", "GridCell", "ColumnHeader", "RowHeader"]) {
                continue;
            }
            if let Some(column) = cell_node.column_index {
                if !seen_columns.insert(column) {
                    out.push(Violation::new(
                        "structure.grid",
                        cell_node,
                        format!("column index {column} is taken twice in its row"),
                    ));
                }
                if let Some(count) = node.column_count
                    && column >= count
                {
                    out.push(Violation::new(
                        "structure.grid",
                        cell_node,
                        format!("column index {column} is past the grid's {count} columns (indices start at 0)"),
                    ));
                }
            }
        }
    }
    // AccessKit's indices are zero-based (`accesskit` 0.25.2
    // `src/lib.rs:2266-2281`), unlike ARIA's.
    let first_row = rows
        .iter()
        .filter_map(|&row| tree.nodes[row].row_index)
        .min();
    if let Some(first) = first_row
        && first != 0
    {
        out.push(Violation::new(
            "structure.grid",
            node,
            format!("its first row index is {first}; AccessKit's row index counts from 0"),
        ));
    }
    if first_column != u64::MAX && first_column != 0 {
        out.push(Violation::new(
            "structure.grid",
            node,
            format!(
                "its first column index is {first_column}; AccessKit's column index counts from 0"
            ),
        ));
    }
    out
}
