# Security policy

Mailbox reads your mail, holds your account tokens and opens mail from anyone. A security bug in it can expose all of that, so I fix such bugs first.

## Supported versions

Only the latest release gets security fixes. Mailbox is built and released by local CI on this machine for Arch Linux on Hyprland.

## Report a vulnerability

Do not post a security bug in a public issue or community channel. This personal home fork has no public security advisory form or discussion forum.

Report it directly to me, in private, with:
- the Mailbox version and your system (Settings › About shows both),
- what an attacker can do, and what they need first (send you a mail, be on your network, run code as you),
- the steps or a sample that shows it. Use test accounts and `example.com` addresses: never send real mail, passwords or tokens.

## What happens next

- I confirm that I received the report, usually within a few days.
- I tell you if I can reproduce it and how I plan to fix it.
- I fix it in a new release and note the fix in the commit history.

Please give me time to release the fix before you publish the details.

## Scope

In scope, for example:
- a mail that runs code, reads files, or loads remote content when the remote content switch blocks it,
- mail parsing, the HTML engine (litehtml) and attachment handling,
- the IMAP, SMTP, Gmail, Microsoft and CalDAV clients (TLS, redirects, untrusted server replies),
- how Mailbox keeps passwords and tokens in the freedesktop Secret Service,
- the release tarball and local build scripts,
- the booking pages.

Out of scope:
- an attacker who already runs code as your user,
- bugs in your mail provider, your desktop or your system's libraries (report those upstream; tell us if Mailbox makes them worse),
- reports from automated scanners with no working example.
