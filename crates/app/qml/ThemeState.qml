import QtQuick
import Mailbox.Ui
import Mailbox

// The theme in use (docs/adr/0019): Mode (system, dark, light) picks the version; the theme (and,
// for the light version, an optional other theme) picks the colors. Mailbox is Theme.qml's own
// Dark and Light; every other theme puts its two palettes in Theme.systemPalettes, so the
// system-dark and system-light ids (and their shadow images) serve every theme the engine makes.
// The editor's draft wins while the editor is open. The choices and remembered state live in
// Mailbox's ThemeStateCore (`crates/app-core/src/theme.rs`); this keeps the QML interface and the
// bindings to the settings, `Themes`, `DesktopTheme` and `Theme`.
QtObject {
    id: state

    // QtCore Settings in Main.qml: { mode, theme, themeLight }.
    required property QtObject appearance
    // What the last run showed, in QtCore Settings too: { dark, palettes }, the version and, as JSON,
    // { dark: { id, palette }, light: { id, palette } }. The engine needs seconds for the themes and
    // the desktop's answer takes a moment: until then the window shows these.
    required property QtObject lastShown

    readonly property var list: Themes.listJson ? JSON.parse(Themes.listJson) : []
    readonly property var desktopPalettes: DesktopTheme.palettesJson ? JSON.parse(DesktopTheme.palettesJson) : null
    readonly property bool desktopFound: DesktopTheme.origin !== ""
    // The version on show.
    readonly property string scheme: coreObject.scheme
    readonly property string activeId: coreObject.activeId
    // The editor's draft: { dark: { palette }, light: { palette }, version }, or null.
    property var draft: null

    // A short result for a theme's card in Settings ("Saved", "Imported").
    signal result(string id, string text)

    property ThemeStateCore core: ThemeStateCore {
        id: coreObject
        desktopReady: DesktopTheme.ready
        desktopDark: DesktopTheme.dark
        desktopOrigin: DesktopTheme.origin
        desktopPalettesJson: DesktopTheme.palettesJson
        themesListJson: Themes.listJson
        mailboxDarkPaletteJson: JSON.stringify(Theme._palettes.dark)
        mailboxLightPaletteJson: JSON.stringify(Theme._palettes.light)
    }

    readonly property list<QtObject> _parts: [
        Connections {
            target: Themes
            function onAnswered(request, json) {
                const done = state._pending[request]
                delete state._pending[request]
                if (done) done(JSON.parse(json))
            }
        },
        Connections {
            target: state.appearance
            function onModeChanged() { state.syncAppearance() }
            function onThemeChanged() { state.syncAppearance() }
            function onThemeLightChanged() { state.syncAppearance() }
        },
        Connections {
            target: state.lastShown
            function onDarkChanged() { state.syncLastShown() }
            function onPalettesChanged() { state.syncLastShown() }
        },
        Connections {
            target: coreObject
            function onAppearanceModeChanged() { state.writeAppearance() }
            function onAppearanceThemeChanged() { state.writeAppearance() }
            function onAppearanceThemeLightChanged() { state.writeAppearance() }
            function onLastShownDarkChanged() { state.writeLastShown() }
            function onLastShownPalettesJsonChanged() { state.writeLastShown() }
        }
    ]

    function syncAppearance() {
        if (!state.appearance) return
        if (coreObject.appearanceMode !== state.appearance.mode)
            coreObject.appearanceMode = state.appearance.mode
        if (coreObject.appearanceTheme !== state.appearance.theme)
            coreObject.appearanceTheme = state.appearance.theme
        if (coreObject.appearanceThemeLight !== state.appearance.themeLight)
            coreObject.appearanceThemeLight = state.appearance.themeLight
    }
    function writeAppearance() {
        if (!state.appearance) return
        if (state.appearance.mode !== coreObject.appearanceMode)
            state.appearance.mode = coreObject.appearanceMode
        if (state.appearance.theme !== coreObject.appearanceTheme)
            state.appearance.theme = coreObject.appearanceTheme
        if (state.appearance.themeLight !== coreObject.appearanceThemeLight)
            state.appearance.themeLight = coreObject.appearanceThemeLight
    }
    function syncLastShown() {
        if (!state.lastShown) return
        if (coreObject.lastShownDark !== state.lastShown.dark)
            coreObject.lastShownDark = state.lastShown.dark
        if (coreObject.lastShownPalettesJson !== state.lastShown.palettes)
            coreObject.lastShownPalettesJson = state.lastShown.palettes
    }
    function writeLastShown() {
        if (!state.lastShown) return
        if (state.lastShown.dark !== coreObject.lastShownDark)
            state.lastShown.dark = coreObject.lastShownDark
        if (state.lastShown.palettes !== coreObject.lastShownPalettesJson)
            state.lastShown.palettes = coreObject.lastShownPalettesJson
    }

    Component.onCompleted: {
        syncAppearance()
        syncLastShown()
        coreObject.draftJson = draft ? JSON.stringify(draft) : ""
    }
    onDraftChanged: coreObject.draftJson = draft ? JSON.stringify(draft) : ""

    // A theme by id as the picker and the editor read it: { id, kind, name, origin, theme?, dark,
    // light }, each version holding a `palette`. Null while the list is still loading.
    function entry(id) {
        // Bindings that call this track the list and desktop state the core reads.
        const items = list
        if (id === "desktop") {
            void desktopPalettes
            void desktopFound
        }
        return JSON.parse(coreObject.entryJson(id))
    }

    function idFor(version) { return coreObject.idFor(version) }

    // The palettes of the theme in use as Theme.systemPalettes takes them; null for Mailbox, and
    // for a theme that is gone or not made yet and that the last run did not show.
    function activePalettes() { return JSON.parse(coreObject.activePalettesJson()) }

    // Keeps what is on show for the next start: both versions, as the desktop can change between
    // light and dark while Mailbox is closed.
    function remember() { coreObject.remember() }

    // The theme in use has the colors that are on show already: a change needs no fade.
    function onShow() {
        return coreObject.onShow(Theme.current, JSON.stringify(Theme.systemPalettes ?? {}))
    }

    // Puts the theme in use (or the draft) on Theme. Main runs it inside the ThemeStage fade.
    function applyNow() {
        const apply = JSON.parse(coreObject.applyNowJson())
        if (apply.systemPalettes) Theme.systemPalettes = apply.systemPalettes
        Theme.current = apply.current
    }

    // Runs a Themes op on its worker; `done(answer)` gets the JSON answer ({ error } on failure).
    property int _request: 0
    property var _pending: ({})
    function call(op, args, done) {
        const id = ++_request
        _pending[id] = done
        Themes.call(id, op, JSON.stringify(args ?? {}))
    }

    // The settings of releases before the theme engine: theme was system | dark | light.
    function migrate() { coreObject.migrate() }
}
