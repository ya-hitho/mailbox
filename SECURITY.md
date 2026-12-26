# Security policy

Mailbox reads your mail, holds your account tokens and opens mail from anyone. A security bug in it can expose all of that, so we fix such bugs first.

## Supported versions

Only the latest release gets security fixes. Mailbox is built and released by local CI on this machine for Arch Linux.

## Report a vulnerability

Do not open a public issue for a security bug.

Report it in private on GitHub: [Report a vulnerability](https://github.com/ya-hitho/mailbox/security/advisories/new) (the repository's **Security** tab, then **Report a vulnerability**). Only the maintainers can see the report.

Please include:
- the Mailbox version and your system (Settings › About shows both),
- what an attacker can do, and what they need first (send you a mail, be on your network, run code as you),
- the steps or a sample that shows it. Use test accounts and `example.com` addresses: never send real mail, passwords or tokens.

## What happens next

- We confirm that we received the report, usually within a few days.
- We tell you if we can reproduce it and how we plan to fix it.
- We fix it in a new release, then publish a GitHub security advisory. We name you in it, unless you ask us not to.

Please give us time to release the fix before you publish the details.

## Scope

In scope, for example:
- a mail that runs code, reads files, or loads remote content when the remote content switch blocks it,
- mail parsing, the HTML engine (litehtml) and attachment handling,
- the IMAP, SMTP, Gmail, Microsoft and CalDAV clients (TLS, redirects, untrusted server replies),
- how Mailbox keeps passwords and tokens (the system keyring: the Secret Service on Linux, the Keychain on macOS, the Credential Manager on Windows),
- the release tarball and local build scripts,
- the booking pages.

Out of scope:
- an attacker who already runs code as your user,
- bugs in your mail provider, your desktop or your system's libraries (report those upstream; tell us if Mailbox makes them worse),
- reports from automated scanners with no working example.
