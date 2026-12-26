//! The Mailbox UI QML module, `Mailbox.Ui`: the generated `Theme` singleton and the components.
//! `qml/Theme.qml` and `qml/shadows/` are generated: run `cargo run -p mailbox-tokens --bin mailbox-gen-theme`.

mod fonts;
mod keymap;

/// Adds the bundled Geist fonts (`fonts/`) to Qt's font database, so `Theme` finds them. Call
/// once, after the QGuiApplication exists and before a QML engine loads anything.
pub fn register_fonts() {
    fonts::ffi::mailbox_register_fonts();
}

/// Registers `Mailbox.Ui` with Qt. Call once, before a QML engine loads anything.
pub fn init() {
    cxx_qt::init_crate!(mailbox_ui);
    cxx_qt::init_qml_module!("Mailbox.Ui");
}
