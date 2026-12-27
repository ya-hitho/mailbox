<p align="center">
  <img src="docs/images/banner-dark.png#gh-dark-mode-only" alt="mailbox. Hyper fast email client for the modern human, written in Rust. Free and open source. For Arch Linux. Under it, the Mailbox window: the sidebar with three accounts, the Unified Inbox and an open thread." width="880">
<img src="docs/images/banner-light.png#gh-light-mode-only" alt="mailbox. Hyper fast email client for the modern human, written in Rust. Free and open source. For Arch Linux. Under it, the Mailbox window: the sidebar with three accounts, the Unified Inbox and an open thread." width="880">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-5a49f0?style=flat-square" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/platform-Arch%20Linux-5a49f0?style=flat-square" alt="Platform: Arch Linux">
  <img src="https://img.shields.io/badge/Rust-2024-5a49f0?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024 edition">
  <img src="https://img.shields.io/badge/Qt-6%20%C2%B7%20QML-5a49f0?style=flat-square&logo=qt&logoColor=white" alt="Qt 6 and QML">
  <a href="https://discord.gg/SWndJDP7tn"><img src="https://img.shields.io/badge/Discord-community-5a49f0?style=flat-square&logo=discord&logoColor=white" alt="Discord: the Mailbox community"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#how-mailbox-compares">Compare</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="https://discord.gg/SWndJDP7tn">Discord</a>
</p>

<br>

<img src="docs/images/dark-film.webp#gh-dark-mode-only" alt="The first start of Mailbox: Add your first account, the address, the provider found, the app password, the checks, Getting your mail, and the Unified Inbox with three accounts.">
<img src="docs/images/light-film.webp#gh-light-mode-only" alt="The first start of Mailbox: Add your first account, the address, the provider found, the app password, the checks, Getting your mail, and the Unified Inbox with three accounts.">

<p align="center"><b>Mailbox</b> is an email client for Arch Linux.<br>Every account in one calm window. A calendar and booking links beside your mail.<br>Your mail stays on your computer.</p>

<table align="center">
  <tr>
    <td align="center" width="240"><a href="docs/bench/README.md"><b>17 ms</b></a><br><sub>from a click to an open mail</sub></td>
    <td align="center" width="240"><a href="docs/adr/0022-mail-pages-drawn-by-the-app.md"><b>No browser inside</b></a><br><sub>HTML mail drawn on the GPU</sub></td>
    <td align="center" width="240"><b>Offline</b><br><sub>read, write and search on a train</sub></td>
  </tr>
</table>

## Install

Mailbox has no bundled runtime on this fork. It is built with the Arch Linux Qt 6 packages and Rust.

### Arch Linux from source

```sh
sudo pacman -S --needed base-devel git rust clang qt6-base qt6-declarative qt6-shadertools qt6-svg qt6-multimedia qt6-webengine
git clone https://github.com/ya-hitho/mailbox.git && cd mailbox
bash scripts/package-local.sh
bash scripts/install-local.sh
~/.local/bin/mailbox --demo
```

`install-local.sh` puts the binary in `~/.local/bin/mailbox` and the desktop entry, icons and
D-Bus service in `~/.local/share`. To update, pull `main` and run the two scripts again.

### Release tarball

The release step builds `mailbox-<version>-<arch>.tar.gz` containing only the `mailbox` binary on
this machine and posts it to the [releases page](https://github.com/ya-hitho/mailbox/releases).
Local CI also installs that build under `~/.local` on the build machine.

```sh
mkdir -p ~/.local/bin
tar -xzf mailbox-<version>-x86_64.tar.gz -C ~/.local/bin
```

More: [install guide](docs/install.md) · [release and local CI](docs/release.md).

## Features

<table>
  <tr>
    <td width="50%" valign="top"><b>One inbox for every account</b><br>Gmail, Outlook, Fastmail, iCloud, Proton and any IMAP or JMAP server, each with its own color.</td>
    <td width="50%" valign="top"><b>Local-first</b><br>Every action changes your computer first and the server after. Press <kbd>Z</kbd> to undo.</td>
  </tr>
  <tr>
    <td valign="top"><b>Search as you type</b><br>Full-text search over all your mail, on your computer, with each key.</td>
    <td valign="top"><b>Calendar and booking links</b><br>Google, Microsoft 365 and CalDAV calendars, and one link where people book your free time.</td>
  </tr>
  <tr>
    <td valign="top"><b>AI agents, on your terms</b><br>A built-in MCP server for Claude Code, Codex, OpenCode, Antigravity and other MCP clients, with access per account and Undo. <a href="docs/guide.md#ai-agents">Connect an agent</a></td>
    <td valign="top"><b>Private by design</b><br>No scripts in mail, remote images blocked until you allow them, tokens in the system keyring.</td>
  </tr>
  <tr>
    <td valign="top"><b>At home on your desktop</b><br>Your desktop's accent color, light and dark mode, 10 themes, native Wayland and a tray icon.</td>
    <td valign="top"><b>Every action has a key</b><br><kbd>Ctrl</kbd>+<kbd>K</kbd> opens the command palette, and <kbd>?</kbd> shows every shortcut.</td>
  </tr>
</table>

## Screenshots

<table>
  <tr>
    <td width="50%">
      <img src="docs/images/dark-calendar.png#gh-dark-mode-only" alt="The calendar week view with events from three accounts.">
<img src="docs/images/light-calendar.png#gh-light-mode-only" alt="The calendar week view with events from three accounts.">
      <p align="center"><b>Calendar.</b> Every account's calendars in one week.</p>
    </td>
    <td width="50%">
      <img src="docs/images/dark-booking.png#gh-dark-mode-only" alt="Booking settings: the booking link, three event types and the hours.">
<img src="docs/images/light-booking.png#gh-light-mode-only" alt="Booking settings: the booking link, three event types and the hours.">
      <p align="center"><b>Booking.</b> Your link, your event types, your hours.</p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="docs/images/dark-palette.png#gh-dark-mode-only" alt="The command palette over an open thread, with Reply, Archive and Move to folder.">
<img src="docs/images/light-palette.png#gh-light-mode-only" alt="The command palette over an open thread, with Reply, Archive and Move to folder.">
      <p align="center"><b>Command palette.</b> Every action, one key away.</p>
    </td>
    <td width="50%">
      <img src="docs/images/dark-settings.png#gh-dark-mode-only" alt="Appearance settings: mode, layout, motion and the themes.">
<img src="docs/images/light-settings.png#gh-light-mode-only" alt="Appearance settings: mode, layout, motion and the themes.">
      <p align="center"><b>Appearance.</b> Your desktop's colors or one of 10 themes, in three layouts.</p>
    </td>
  </tr>
</table>

## How Mailbox compares

Most others show mail in a browser engine. Mailbox lays it out with [litehtml](https://github.com/litehtml/litehtml) and draws it on the GPU itself; Flectar Mail also skips the browser, with Blitz.

| | No browser inside<br><sub>HTML mail without Chromium, WebKit or Gecko</sub> | Native app<br><sub>not Electron or a web page</sub> | Mail | Calendar | Booking links | Your mail stays on your computer<br><sub>works offline</sub> | Linux | macOS | Windows | Free and open source |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Mailbox** | ✅ | ✅ Qt Quick | ✅ | ✅ | ✅ ¹ | ✅ | ✅ | — | — | ✅ MIT |
| Thunderbird | ❌ Gecko | ❌ | ✅ | ✅ | paid web service | ✅ | ✅ | ✅ | ✅ | ✅ |
| Evolution | ❌ WebKitGTK | ✅ GTK | ✅ | ✅ | ❌ | ✅ | ✅ | ❌ | ❌ | ✅ |
| KMail | ❌ Qt WebEngine | ✅ Qt Widgets | ✅ | in Kontact | ❌ | ✅ | ✅ | ❌ | ❌ | ✅ |
| Geary | ❌ WebKitGTK | ✅ GTK | ✅ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | ✅ |
| Mailspring | ❌ Chromium | ❌ Electron | ✅ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Godwit | ❌ system web view | ✅ ² | ✅ | ❌ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Nimbra | ❌ system web view | ✅ GPUI | ✅ | ❌ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Penguin Mail | ❌ WebKitGTK, WebView2 | ✅ GTK | ✅ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Flectar Mail | ✅ Blitz | ✅ Slint | ✅ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Superhuman | ❌ Chromium | ❌ Electron | ✅ | ✅ | paid | partly ³ | ❌ | ✅ | ✅ | ❌ |
| Spark Desktop | ❌ Chromium | ❌ Electron | ✅ | ✅ | | ❌ ⁴ | ❌ | ✅ | ✅ | ❌ |
| Notion Calendar | | ❌ Electron | ❌ | ✅ | ✅ | ❌ | ❌ | ✅ | ✅ | ❌ |
| Morgen | | ❌ Electron | ❌ | ✅ | paid | ❌ | ✅ | ✅ | ✅ | ❌ |

<sub>Mailbox on this fork is Arch Linux only. The other rows are the upstream comparison. Checked on 2026-12-07 against each app's own site, docs or package; the Windows column and the Nimbra, Penguin Mail and Flectar Mail rows on 2026-12-17. ¹ The public booking page runs on a hosted service that reads the calendars you connect; your mail never goes there. ² Godwit's main window is drawn by its own toolkit; its reader and compose window are web pages. ³ Superhuman keeps the inbox on your computer, but needs its paid account and keeps some data on its servers. ⁴ Spark keeps your sign-in on its servers. A cell is wrong? [Open an issue](https://github.com/ya-hitho/mailbox/issues).</sub>

## More

<details>
<summary><b>Accounts and providers</b></summary>
<br>

| Provider | Sign-in | Mail | Calendar |
| --- | --- | --- | --- |
| Gmail and Google Workspace | Google sign-in or app password | IMAP, SMTP | Google Calendar |
| Outlook.com and Microsoft 365 | Microsoft sign-in | IMAP, SMTP or Microsoft Graph | Microsoft Graph |
| Fastmail | Fastmail sign-in or app password | IMAP, SMTP | CalDAV |
| iCloud | App password | IMAP, SMTP | CalDAV |
| Yahoo, AOL, Zoho, GMX, WEB.DE, Yandex | App password | IMAP, SMTP | CalDAV |
| Proton Mail | [Proton Mail Bridge](https://proton.me/mail/bridge) password | IMAP, SMTP through Bridge | — |
| A JMAP server, such as Stalwart | Password | JMAP, found from your address, with push | CalDAV, with push when it is on the same server |
| Any other server | Password | IMAP, SMTP, found from your address | CalDAV, when the server publishes it |

Type your address, and Mailbox finds the servers. For a custom domain, it reads the domain's mail records. When a server offers JMAP (`/.well-known/jmap` or a `_jmap._tcp` record), Mailbox uses it in place of IMAP and SMTP: one connection reads, sends and pushes new mail and calendar changes, so nothing polls.

</details>

<details>
<summary><b>Keyboard shortcuts</b></summary>
<br>

| Navigate | | Act | | Write | |
| --- | --- | --- | --- | --- | --- |
| Next / previous | <kbd>J</kbd> <kbd>K</kbd> | Archive | <kbd>E</kbd> | Compose | <kbd>C</kbd> |
| Open / back | <kbd>Enter</kbd> <kbd>Esc</kbd> | Move to folder | <kbd>V</kbd> | Reply | <kbd>R</kbd> |
| Search | <kbd>/</kbd> | Star | <kbd>S</kbd> | Reply all | <kbd>Shift</kbd> <kbd>R</kbd> |
| Command palette | <kbd>Ctrl</kbd> <kbd>K</kbd> | Read or unread | <kbd>U</kbd> | Forward | <kbd>F</kbd> |
| Go to account 1–9 | <kbd>G</kbd> <kbd>1</kbd>–<kbd>9</kbd> | Delete | <kbd>#</kbd> | Send | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Mail / calendar | <kbd>G</kbd> <kbd>M</kbd> · <kbd>G</kbd> <kbd>C</kbd> | Undo | <kbd>Z</kbd> | Settings | <kbd>Ctrl</kbd> <kbd>,</kbd> |

Press <kbd>?</kbd> in the app to see every shortcut. Settings › Keyboard changes them: choose the Superhuman, the Gmail or the Thunderbird preset, or add keys of your own.

</details>

## Documentation

| Document | Content |
| --- | --- |
| [User guide](docs/guide.md) | Google Calendar, AI agents (MCP), sender photos, notifications, the system theme. |
| [Install](docs/install.md) | The Arch Linux source build, the release tarball, Qt packages and the system keyring. |
| [Release](docs/release.md) | How local CI checks each push, builds this machine and posts the release. |
| [Report a bug](docs/bug-report.md) | What to put in a bug report, where the log and crash files are, and what to remove first. |
| [Security](SECURITY.md) | How to report a vulnerability in private, and what is in scope. |
| [Contributing](CONTRIBUTING.md) | The crates, the dev tools, and the rules for a good change. |
| [Decisions](docs/adr/) | Architecture decision records. |
| [Glossary](CONTEXT.md) | The words Mailbox uses in code and UI. |
| [Agent rules](AGENTS.md) | The rules for OpenCode and every agent, and [lessons by area](docs/agents/). |

## Google security audit (CASA)

To let you sign in to Gmail with Google, an app that reads your mail must pass Google's verification, and that includes an independent security audit: [CASA](https://appdefensealliance.dev/casa) (Cloud Application Security Assessment). Until it passes, Google limits the app to 100 people.

I paid for the audit with my own money. An authorized lab tests Mailbox's source code against the CASA requirements, and Google then reviews its report. The audit is in progress now. Until then, new Gmail and Google Workspace accounts connect with an [app password](https://myaccount.google.com/apppasswords); after it passes, Google sign-in comes back for everyone.

## Community and support

- **Talk:** [Discord](https://discord.gg/SWndJDP7tn) · [Discussions](https://github.com/ya-hitho/mailbox/discussions) (questions and ideas)
- **Report a bug:** [what to send](docs/bug-report.md)
- **Contribute:** [CONTRIBUTING.md](CONTRIBUTING.md)
- **How it is made:** by one developer with AI agents, from written rules ([AGENTS.md](AGENTS.md)) and [decision records](docs/adr/)

## Credits

Mailbox is based on [Hyperbox](https://github.com/daedlock/hyperbox), originally created by Hossam Saraya.

## License

Mailbox is free software under the [MIT License](LICENSE).

The interface uses [Geist and Geist Mono](https://github.com/vercel/geist-font), and the logo uses [Space Grotesk](https://github.com/floriankarsten/space-grotesk), all under the SIL Open Font License 1.1. Company logos are [provided by Logo.dev](https://www.logo.dev).

<br>

<p align="center">
  <img src="crates/desktop/data/icons/hicolor/64x64/apps/email.mailbox.Mailbox.png" width="32" height="32" alt="">
</p>
