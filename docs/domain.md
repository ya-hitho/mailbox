# The domain: mailbox.email

This is the upstream domain and Cloudflare DNS record. This personal home fork does not run these upstream services unless the build sets `MAILBOX_DOMAIN` in `.cargo/config.toml` to another domain.

The upstream owner bought `mailbox.email` at Namecheap on 2026-11-29 (WHOIS privacy on, auto-renew on). Namecheap is the registrar only: its nameservers are `arya.ns.cloudflare.com` and `pete.ns.cloudflare.com`. Make all DNS changes in Cloudflare (the upstream owner's personal account, Free plan, zone id `9a4eba05ee354ee8e2e9d3a1b17f72e4`), never in Namecheap. The old "Redirect Domain" entry at Namecheap has no effect.

## Names

| Name | What | How |
| --- | --- | --- |
| `mailbox.email` | The landing page (repo `daedlock/hushbox-site`) | Custom domain of the Pages project `hushbox` |
| `www.mailbox.email` | 301 to `https://mailbox.email/<path>` (the query stays) | Redirect rule "www to apex (301)" |
| `book.mailbox.email` | The booking service | Custom domain of the Worker `mailbox-booking` (`routes` in `services/booking/wrangler.jsonc`) |
| `r2.mailbox.email` | The image host: logos and link icons of signatures | Custom domain of the Worker `mailbox-images` (`routes` in `services/images/wrangler.jsonc`), R2 bucket `mailbox-images` |
| `mailbox-booking.hossam-saraya.workers.dev` | The same Worker | Stays on: app builds from before the domain call it |

The old Worker `hushbox-booking` and the D1 database `hushbox-booking` are not used by the domain. Do not remove them without the upstream owner.

## DNS records

| Type | Name | Content | Proxy | Made by | Why |
| --- | --- | --- | --- | --- | --- |
| CNAME | `mailbox.email` | `hushbox-9rr.pages.dev` | on | Pages custom domain | The landing page (Cloudflare flattens the CNAME at the apex) |
| AAAA | `www` | `100::` | on | by hand | A name for the redirect rule only; no request reaches an origin |
| (Worker) | `book` | Worker `mailbox-booking` | on | Worker custom domain | The booking service. Do not edit it by hand |
| MX | `mailbox.email` | `route1.mx.cloudflare.net` (94), `route2` (26), `route3` (32) | – | Email Routing | Receives mail for the aliases (see Mail) |
| TXT | `mailbox.email` | `v=spf1 include:_spf.mx.cloudflare.net ~all` | – | Email Routing | SPF. The only SPF record of the apex. It covers forwarded mail and Email Sending, which uses the same Cloudflare senders |
| TXT | `cf2024-1._domainkey` | `v=DKIM1; h=sha256; k=rsa; p=…` | – | Email Routing | DKIM for forwarded mail |
| MX | `cf-bounce` | `route1/2/3.mx.cloudflare.net` (94, 26, 32) | – | Email Sending | The return path (envelope sender) of sent mail; bounces come back here |
| TXT | `cf-bounce` | `v=spf1 include:_spf.mx.cloudflare.net ~all` | – | Email Sending | SPF of the return path. It is on a subdomain, so the apex keeps one SPF record |
| TXT | `cf-bounce._domainkey` | `v=DKIM1; h=sha256; k=rsa; p=…` | – | Email Sending | DKIM of mail from the apex (selector `cf-bounce`, `d=mailbox.email`), so DMARC aligns |
| MX | `cf-bounce.notify` | `route1/2/3.mx.cloudflare.net` (94, 26, 32) | – | Email Sending | The return path of booking mail (`book@notify.mailbox.email`) |
| TXT | `cf-bounce.notify` | `v=spf1 include:_spf.mx.cloudflare.net ~all` | – | Email Sending | SPF of that return path |
| TXT | `cf-bounce._domainkey.notify` | `v=DKIM1; h=sha256; k=rsa; p=…` | – | Email Sending | DKIM of booking mail (`d=notify.mailbox.email`), so DMARC aligns |
| TXT | `_dmarc.notify` | `v=DMARC1; p=reject;` | – | Email Sending | DMARC of the booking subdomain. It replaces the apex record for `notify`: stricter, and it asks for no reports |
| TXT | `_dmarc` | `v=DMARC1; p=quarantine; rua=mailto:dmarc@mailbox.email` | – | by hand | DMARC; reports come to the `dmarc@` alias. Email Sending suggests `v=DMARC1; p=reject;`: the upstream record keeps this value because it also asks for reports |
| TXT | `mailbox.email` | `google-site-verification=…` | – | Google verification session | Google Search Console owns the domain with it. Never change or delete it |

Email Routing and Email Sending make and keep their own records. To see them: `./deploy.sh email routing dns get mailbox.email` and `./deploy.sh email sending dns get mailbox.email` (in `services/booking`).

## Mail

**Email Routing** (on since 2026-11-29). Each alias forwards to the upstream owner's address `the upstream owner’s personal address`, a destination address that was verified on 2026-02-20. The catch-all is off (it drops). There is no `noreply@`.

| Alias | Rule name |
| --- | --- |
| `support@mailbox.email` | `support@ to upstream owner` |
| `security@mailbox.email` | `security@ to upstream owner` (the contact in `/.well-known/security.txt`) |
| `hello@mailbox.email` | `hello@ to upstream owner` |
| `privacy@mailbox.email` | `privacy@ to upstream owner` |
| `legal@mailbox.email` | `legal@ to upstream owner` |
| `abuse@mailbox.email` | `abuse@ to upstream owner` |
| `postmaster@mailbox.email` | `postmaster@ to upstream owner` |
| `dmarc@mailbox.email` | `dmarc@ to upstream owner` (DMARC reports) |

To add an alias: `./deploy.sh email routing rules create mailbox.email --match-type literal --match-field to --match-value <alias>@mailbox.email --action-type forward --action-value the upstream owner’s personal address --name "<alias>@ to upstream owner"`.

**Email Sending** (on since 2026-11-29 for the apex, since 2026-11-30 for `notify.mailbox.email`). The booking Worker sends from `book@notify.mailbox.email` through its `EMAIL` binding (`send_email` and `MAIL_FROM` in `services/booking/wrangler.jsonc`). It is transactional mail only. Booking mail has its own subdomain, so a host who abuses it hurts the reputation of `notify` only, never the mail of the apex aliases. On the Workers Free plan, Email Sending delivers only to verified destination addresses of the account; mail to any other person needs the Workers Paid plan (3,000 mails a month included, then $0.35 per 1,000). A refused mail is a failed job that `cron.ts` retries a few times and then stops.

## HTTPS

SSL/TLS mode Full (strict), Always Use HTTPS on, minimum TLS 1.2, TLS 1.3 on. HSTS is off: turn it on only when every name above answers over HTTPS.

## Check

```sh
doh() { curl -s -H 'accept: application/dns-json' "https://cloudflare-dns.com/dns-query?name=$1&type=$2"; }
doh mailbox.email NS; doh mailbox.email MX; doh mailbox.email TXT; doh _dmarc.mailbox.email TXT
doh cf-bounce.mailbox.email MX; doh cf-bounce.mailbox.email TXT; doh cf-bounce._domainkey.mailbox.email TXT
doh cf-bounce.notify.mailbox.email MX; doh cf-bounce._domainkey.notify.mailbox.email TXT; doh _dmarc.notify.mailbox.email TXT
curl -sI https://mailbox.email/ | head -1
curl -sI https://www.mailbox.email/x?y=1 | grep -i -e '^HTTP' -e '^location'
curl -s https://mailbox.email/.well-known/security.txt
curl -sI https://book.mailbox.email/ | grep -i -e '^HTTP' -e '^location'   # 302 to https://mailbox.email
curl -sI https://mailbox-booking.hossam-saraya.workers.dev/ | head -1
```
