#!/usr/bin/env python3
"""Every app icon file, from the brand SVGs in brand/: verbatim copies of `project/mailbox-brand/` in the
Mailbox Brand artifact (page "Mailbox brand (current)", hand-off 2026-11-28; its rules are in brackets).

- hicolor/scalable/apps/email.mailbox.Mailbox.svg and hicolor/<px>x<px>/apps/email.mailbox.Mailbox.png:
  the installed app icon, the indigo box [one icon for light and dark desktops].
- hicolor/symbolic/apps/email.mailbox.Mailbox[-clear]-symbolic.svg: the one-colour depth glyph (right face at
  60 %) that the desktop recolours, for the tray [top bars, trays and panels]: mail waits, or inbox clear.
- crates/ui/images/mailbox-icon.png and @2x: the app icon in the app (first run, 48 px) and the notification.
- crates/ui/images/mailbox-empty.png and @2x: the empty box [“Inbox clear” states], 128 px.
- crates/ui/images/tray/email.mailbox.Mailbox-tray-{waits,clear}-<px>.png: the white glyph, for a tray that
  takes pixmaps only (the app makes the black one); the depth glyph at every size
  [16, 24 and 32 px: the depth glyph].
- dev/: the icon of a dev profile (a debug build): the app icon with a "DEV" pill, so the launcher and the
  taskbar tell it from the release app. The app installs it under the profile's app ID (dev_launcher.rs).
  It is not a brand file: the letters are strokes, so the icon needs no font.
- The macOS icons (the app icon, the DMG's volume icon, the menu bar glyphs) come from macos/build.py,
  on a Mac with Xcode.
The PNGs are rsvg-convert renders, as the brand's own mailbox-<px>.png are.
Run after the brand files change: python3 crates/desktop/data/icons/build.py"""
import pathlib
import shutil
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
BRAND = HERE / 'brand'
IMAGES = HERE.parents[2] / 'ui' / 'images'
APP_ID = 'email.mailbox.Mailbox'
HICOLOR = (16, 22, 24, 32, 48, 64, 96, 128, 256, 512)
TRAY = (16, 20, 22, 24, 32, 40, 44, 48, 64)
DEV = (16, 24, 32, 48, 64, 128, 256)
# An amber pill over the lower half of the box, and D, E and V as dark strokes, 26 px high and 20 px wide.
DEV_PILL = '''<g>
  <rect x="9" y="75" width="110" height="48" rx="14" fill="#ffb020" stroke="#1b1206" stroke-opacity=".35" stroke-width="2"/>
  <path d="M27 86 V112 H35 Q47 112 47 99 Q47 86 35 86 Z M74 86 H54 V112 H74 M54 99 H70 M81 86 L91 112 L101 86"
        fill="none" stroke="#1b1206" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>
 </g>
'''


def copy(svg, out):
    out.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(BRAND / svg, out)


def main():
    copy('mailbox.svg', HERE / 'hicolor' / 'scalable' / 'apps' / f'{APP_ID}.svg')
    copy('mailbox-symbolic.svg', HERE / 'hicolor' / 'symbolic' / 'apps' / f'{APP_ID}-symbolic.svg')
    copy('mailbox-clear-symbolic.svg', HERE / 'hicolor' / 'symbolic' / 'apps' / f'{APP_ID}-clear-symbolic.svg')
    for px in HICOLOR:
        render('mailbox.svg', px, HERE / 'hicolor' / f'{px}x{px}' / 'apps' / f'{APP_ID}.png')
    render('mailbox.svg', 48, IMAGES / 'mailbox-icon.png')
    render('mailbox.svg', 96, IMAGES / 'mailbox-icon@2x.png')
    render('mailbox-empty.svg', 128, IMAGES / 'mailbox-empty.png')
    render('mailbox-empty.svg', 256, IMAGES / 'mailbox-empty@2x.png')
    for px in TRAY:
        render('mono-mailbox-depth-white.svg', px, IMAGES / 'tray' / f'{APP_ID}-tray-waits-{px}.png')
        render('mono-mailbox-depth-clear-white.svg', px, IMAGES / 'tray' / f'{APP_ID}-tray-clear-{px}.png')
    dev = HERE / 'dev' / 'scalable.svg'
    dev.parent.mkdir(parents=True, exist_ok=True)
    dev.write_text((BRAND / 'mailbox.svg').read_text().replace('</svg>', ' ' + DEV_PILL + '</svg>'))
    for px in DEV:
        subprocess.run(['rsvg-convert', '-w', str(px), '-h', str(px), str(dev), '-o', str(HERE / 'dev' / f'{px}.png')],
                       check=True)
    print('ok')


if __name__ == '__main__':
    main()
