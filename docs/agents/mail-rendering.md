# Mail pages, reader, PDF and composer

## Mail pages
- HTML mail is themed and parsed in `mailbox-app-core::html`, laid out by headless Blitz in
  `crates/app-rune/src/mail/blitz_layout.rs`, and drawn by the Rune reader in
  `crates/app-rune/src/mail/html.rs`. No browser engine is embedded and Blitz never fetches
  network resources.
- Keep the parser tolerant of real-world mail HTML and keep scripts, forms, meta refresh, styles
  outside Blitz and blocked remote content out of the layout path.
- Remote images are fetched through the service only under the reader policy: blocked by default,
  then allowed for one message or for a sender.
- The reader shows plain text, HTML body, original source and an outbox reader through the shared
  message view state.

## PDF
- PDF export uses `mailbox-app-core::pdf_export` (a pure Rust PDF 1.4 writer). It does not use
  Qt, litehtml C++ or cxx-qt. It writes headers, wrapped text, links, JPEG images and `[image]`
  placeholders.
- PDF attachment preview uses the Rust PDF path and falls back to metadata when rendering is not
  available.

## Composer
- Compose state and HTML serialization live in `mailbox-app-core::compose` and
  `crates/app-rune/src/compose.rs`. The editor keeps marks, links, quotes, lists, snippets,
  signatures, attachments, drafts and send options in the unified state.
- Drafts are saved through the real service and restored across restarts. Rich HTML and plain
  text conversion must keep quote levels and code blocks.
- Attachments carry paths and bytes; inline images use content ids. Files come from the native
  file dialog and are copied into the draft store before sending when needed.
- Native spellcheck uses the Rune text-edit integration, configured by the compose spelling
  setting. A system Hunspell dictionary is a runtime dependency, not bundled.
