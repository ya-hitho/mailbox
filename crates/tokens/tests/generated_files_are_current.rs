//! Fails when crates/ui holds generated files older than tokens.json or the bundle's icon table.

#[test]
fn generated_files_are_current() {
    let root = mailbox_tokens::ui_crate_dir();
    for (path, bytes) in mailbox_tokens::default_outputs().expect("tokens and icons convert") {
        let on_disk = std::fs::read(root.join(&path)).unwrap_or_default();
        assert!(
            on_disk == bytes,
            "crates/ui/{} is out of date: run `cargo run -p mailbox-tokens --bin mailbox-gen-theme`",
            path.display()
        );
    }
}
