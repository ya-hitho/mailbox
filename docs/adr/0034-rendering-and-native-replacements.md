# 0034: Mail rendering and native replacements

Date: 2026-12-28. Status: accepted (owner, 2026-12-28). Extends 0032. Replaces 0022's Qt drawing parts and the Qt parts of 0025 and 0028 at Phase 7 cutover.

## Decision

### HTML mail
- Keep litehtml and its vendored source with every `Mailbox:` patch. No web engine and no fallback browser.
- Make `crates/render` toolkit-neutral. It parses and lays out mail in a shared layout worker, measures text with the Rune/Parley text stack or a shared Parley layer, decodes images off the UI thread, and produces a draw list. The Rune mail view draws that list through Rune canvas and shapes.
- Layout never runs on the UI thread. Width-only relayout reuses the parsed document where litehtml allows. Results carry document, font, zoom, image policy and width stamps. Stale results are dropped as today.
- Keep selection, links, link context menu, plain text alternative, quote folding, dark theme mapping, remote image policy, image fetch through rustls with no redirects and 8 MiB cap, and attachment handling.
- Port `tools/fidelity` to the Rune view. Every litehtml patch keeps its regression test. Do not accept a worse fidelity score without owner approval.
- Features that litehtml does not support stay unsupported: web fonts, CSS grid, transforms, animations and `::after` overlays. A mail that reads badly is fixed in the page CSS or container when the fault is there.

### Composer and rich text
- Use Rune `TextEdit` rich editing features: inline marks, pill chips, paragraph blocks, multi-caret if used, bounded undo, IME, spell marks and HTML clipboard import and export.
- Keep a Mailbox rich text model and HTML serializer for mail parts. Never send toolkit HTML or plain text output as the mail body. Rune HTML clipboard output is for exchanging content with other apps only.
- Keep current rich text features: bold, italic, underline, strikethrough, code, lists, quotes, links, images and the checks before send. Keep signatures, snippets, recipient chips, autocomplete, attachment tray, drag and drop and draft recovery.
- Spell checking stays with `mailbox-spell` and Rune text marks. Composition, selection and spell updates stay off the layout path where possible.

### Attachments and media
- Use Poppler GLib through `poppler-rs` and `poppler-sys-rs` for PDF preview. Arch package `poppler-glib` is the runtime dependency.
- Render PDF pages on a worker thread to RGBA and upload as a Rune image. Keep the existing page cache and lifetime limits. Never render or decode on the UI thread.
- Use Rune media (`rune-media-av`) with GStreamer runtime libraries for video and audio preview. Keep thumbnails, seek, pause and view lifetime safe. Do not add a separate mpv process unless a Phase 1 spike finds a hard gap.
- Keep image, text, media and mail attachment preview states. Large files and unsupported formats show the current error or fallback states.

### File dialogs, clipboard and drag and drop
- Use Rune `native-file-dialog` over the XDG desktop portal for open, save and folder dialogs.
- Use Rune clipboard, drag source and drop target APIs for files, images, rich HTML and plain text.
- Remove Qt C++ helpers for clipboard files, drag and drop, attachment cache, PDF plan and render, rich text formatting and wheel handling at cutover.
- Move needed helpers into `app-core`, `mailbox-render`, Rune widgets or existing Rust crates. Keep a small toolkit-neutral C/C++ shim only when a library has no Rust binding and the owner agrees.

## Consequences
- The mail reading path is the first Phase 3 slice and the main Phase 1 render spike.
- PDF and media preview depend on Arch runtime packages: `poppler-glib`, `gstreamer`, GStreamer base, good and bad plugins and codec plugins as needed.
- The composer owns its mail serialization independent of Rune's clipboard HTML.
- Qt types disappear from `mailbox-render` and the shared UI flow.
