# 0033: Rune UI kit, tokens and desktop integration

Date: 2026-12-28. Status: accepted (owner, 2026-12-28). Extends 0032. Replaces 0003, 0005, 0019 and 0029 at Phase 7 cutover.

## Decision

### UI kit and tokens
- Build `mailbox-ui` as an owned token-driven kit on Rune primitives. Borrow behavior patterns from `rune-headless` and `rune-kit` where useful. Do not adopt `rune-kit` visual components.
- Layouts use flex, grid and block layout. No absolute geometry computed from other elements. Intrinsic element sizes, modals and overlays placed over a window are exceptions. Component-only values stay named constants with a comment that names the design rule they copy.
- `tokens.json` is the source for colors, type, spacing, radius, sizes, shadows, durations, easing, springs, timing and gestures. `icons.js` is the source for icon paths. Generated Rust and Rune style data is the only view input for these values.
- All colors stay authored in OKLCH. Dark and Light palettes, the System palette from desktop sources, ten stock themes, custom `.mailbox-theme` files and the three layouts (`classic`, `islands`, `inverted`) keep the current behavior and contrast audit.
- Shadows use Rune's analytic Gaussian shadows with `sigma = blur / 2`, matching the tokens and 0002's rule. Sharp rings and inset highlight stay separate token layers.
- Type uses the 15 current styles with fixed line heights and CSS-like half-leading. Bundled Geist and Geist Mono remain the defaults. The Settings UI font choice and text scale (0.92, 1, 1.125) remain.
- First-frame theme uses the cached desktop theme and last shown theme before the window shows. The 100 ms startup fallback remains. Theme changes cross-fade. Reduced motion applies.
- Tokens stay the source of truth. The token audit tests remain. A second lint rejects raw visual values and raw key literals in UI code.

### Text, keyboard and accessibility
- Rune and Parley shape and render text. Font smoothing and hinting are chosen by capture review against the current design and measured for sharpness at fractional scale.
- Text styles keep family, size, weight, letter spacing and line height. Truncation, wrapping and baseline behavior keep the design rules.
- The keymap crate stays the source of every action id and key. Rune key handling maps key events to action ids. Keys never appear in view code outside the keymap. Tooltips, menus, command palette and the `?` sheet show shortcuts.
- Every interactive control has an accessibility role, name, description and state. Icon-only controls have names. Focus order matches visual order. Keyboard-only use and IME work on every screen.
- Focus rings use the focus tokens and are visible on every keyboard focus target.

### Window chrome and desktop services
- Use Rune `Titlebar` and CSD. On Hyprland, the compositor confirms server decorations, so the compositor draws the frame for both tiled and floating windows; Rune cannot force `own_frame` against confirmed Server decoration. On compositors that confirm client-side decorations, the app draws the frame and shadow. Owner-approved rule after the Phase 1 spike.
- Rounded corners are 12 or 16 px on app-drawn frames. The app draws window shadow through Rune window chrome capabilities where it draws the frame.
- Keep existing Rust platform modules first for app identity, D-Bus activation, single instance, the profile launcher socket, `--silent`, `--toggle`, tray, notifications, autostart and quit coordination. Replace a module only if a Phase 1 spike proves the Rune built-in equal or better.
- Rune owns windowing, input, menus, clipboard, drag and drop, file dialogs and media.
- Use Rune `native-file-dialog` over the XDG desktop portal. Use Rune clipboard and drop and drag APIs. Keep portal behavior on Hyprland.
- Use `rune-media-av` on Linux with runtime GStreamer plugins. No separate mpv layer, GTK stack or Ashpd stack unless a Phase 1 spike finds a hard gap and the owner agrees.
- Quit keeps bounded waits: at most 500 ms for local work and 100 ms for notification withdrawal, and no wait when nothing is pending.
- Hidden windows and idle screens stop animation loops and frame callbacks. Memory trimming and lazy page creation follow the measured memory rules.

## Consequences
- The UI kit is a project-owned crate with its own tests, gallery and golden captures.
- Desktop services stay stable while the UI changes. `SUPER + 2`, D-Bus activation, tray behavior and notifications keep working.
- Any Rune built-in that replaces a platform module needs measurements and a recorded decision.
