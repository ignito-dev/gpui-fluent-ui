// The check of the doc test on `component_docs::registered`.
//
// Not a module of the crate: `component_docs.rs` pastes this file into that
// doc test, which calls it with the pages it registers.

/// Fails unless the pages in `docs/components/` are the `registered` ones,
/// and the index links each of them.
fn check(registered: &[&str]) {
    let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/components");
    let mut pages: Vec<String> = std::fs::read_dir(&docs)
        .expect("docs/components exists")
        .map(|entry| {
            let name = entry.expect("a readable entry").file_name();
            name.into_string().expect("a UTF-8 name")
        })
        .filter_map(|name| name.strip_suffix(".md").map(str::to_owned))
        .filter(|name| name != "README")
        .collect();
    pages.sort();
    let mut listed: Vec<String> = registered.iter().map(|id| id.to_string()).collect();
    listed.sort();
    assert_eq!(
        pages, listed,
        "docs/components/*.md and the pages registered in \
         crates/gpui-fluent-ui/src/component_docs.rs differ"
    );
    let index =
        std::fs::read_to_string(docs.join("README.md")).expect("docs/components/README.md exists");
    for page in &pages {
        assert!(
            index.contains(&format!("({page}.md)")),
            "docs/components/README.md does not link {page}.md"
        );
    }
}
