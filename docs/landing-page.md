# Landing page

The marketing page lives in one file at the repository root: [`index.html`](../index.html). HTML plus Tailwind
(configured inline, loaded from the CDN), no build step, no bundler, no second stylesheet. It follows
[DESIGN.md](../DESIGN.md) and every link and image points at the public repository, so the file works the same from a
local `file://` open, from GitHub, or from a Worker.

**Live:** <https://flowvoice.sagarkarmoker.me>

## How it is deployed

It is not a Pages project. It is an **assets-only Worker** named `flowvoice`, and the hostname is a Worker custom
domain bound to that script:

| | |
| --- | --- |
| Account | `2645348db4adb4a494728e92c5bfc8c0` (Sagarkarmoker.official@gmail.com's Account) |
| Worker | `flowvoice` (assets only — no `main_module`, no JavaScript) |
| Custom domain | `flowvoice.sagarkarmoker.me`, zone `sagarkarmoker.me` |
| DNS | proxied AAAA `100::` in the zone, created by the custom-domain binding |
| Asset config | `html_handling: auto-trailing-slash`, `not_found_handling: single-page-application` |
| workers.dev | <https://flowvoice.sagarkarmoker.workers.dev> (same content) |

### Deploying a change

Either use Wrangler:

```bash
cd "$(mktemp -d)"
cp /path/to/FlowVoice/index.html .
printf 'name = "flowvoice"\ncompatibility_date = "2026-12-30"\n[assets]\ndirectory = "."\nhtml_handling = "auto-trailing-slash"\nnot_found_handling = "404-page"\n' > wrangler.toml
npx wrangler deploy
```

or call the API directly, in the three steps Cloudflare documents for
[direct uploads](https://developers.cloudflare.com/workers/static-assets/direct-upload/):

1. `POST /accounts/{account}/workers/scripts/flowvoice/assets-upload-session` with a manifest of
   `{ "/index.html": { "hash": <first 32 hex chars of sha256>, "size": <bytes> } }`. The response carries a `jwt` and the
   `buckets` that still need uploading. **The hash must be 32 hex characters** — a full 64-character sha256 is rejected
   with `Invalid manifest: file hash size of 64 is too large`.
2. `POST /accounts/{account}/workers/assets/upload?base64=true` with the `jwt` as the bearer token and a multipart body
   of `hash=base64(file)` fields. The response carries the completion `jwt`.
3. `PUT /accounts/{account}/workers/scripts/flowvoice` with a single multipart `metadata` part:

   ```json
   {
     "assets": {
       "jwt": "<completion jwt>",
       "config": { "html_handling": "auto-trailing-slash", "not_found_handling": "404-page" }
     },
     "compatibility_date": "2026-12-30",
     "observability": { "enabled": true }
   }
   ```

No `main_module` and no module part — that is what makes it assets-only.

## The redirect rule that used to swallow the hostname

The zone had a catch-all **Dynamic Redirect**: `expression: true`, 301 → `sagarkarmoker.is-a.dev`. Because
`flowvoice.sagarkarmoker.me` is proxied, that rule answered before the Worker ever saw the request.

It now reads:

```
not (http.host eq "flowvoice.sagarkarmoker.me")
```

so every other host keeps redirecting while the subdomain reaches the Worker. `skip` is not available in the
`http_request_dynamic_redirect` phase (`'skip' is not a valid value for action`), which is why the rule was narrowed
instead of preceded by an exception. The apex and `www` are unproxied (Vercel) and were never affected.

Anyone who loaded the subdomain while that rule was live has a **permanent (301) redirect cached in their browser**, and
the browser will keep sending them to `sagarkarmoker.is-a.dev` even though the server now answers `200`. The server
cannot revoke a cached 301: the browser cache is cleared with a hard reload (Ctrl/Cmd+Shift+R), DevTools → Network →
*Disable cache*, or browsing data for the site. A private window is the quickest way to confirm the fix is live.

### Any path renders the page

`not_found_handling` is `single-page-application`, so a stray URL such as
`https://flowvoice.sagarkarmoker.me/sagarkarmoker.is-a.dev` — the sort of thing a mistyped or stale link produces —
returns the landing page with `200` instead of a bare 404, and never redirects anywhere. The API value is
`single-page-application`; `single-page-app` is rejected (`not_found_handling must be one of single-page-application,
404-page, none`).

## Checking a deploy

```bash
curl -sS -o /tmp/live.html -w '%{http_code}\n' https://flowvoice.sagarkarmoker.me/
sha256sum /tmp/live.html index.html     # the two must match
curl -sS -o /dev/null -w '%{http_code}\n' https://flowvoice.sagarkarmoker.me/some/path  # 200, the page itself
```

The Worker serves the file with `cache-control: public, max-age=0, must-revalidate` and an `etag` equal to the asset
hash, so a redeploy is visible on the next request.

## What the page needs from this repository

- `docs/screenshots/dictation.png` — fetched through
  `https://github.com/SagarKarmoker/FlowVoice/raw/main/docs/screenshots/dictation.png`, so replacing that file updates
  the live page without a redeploy.
- `DESIGN.md` — the token source the page was built against.
- The release files it links to — `https://github.com/SagarKarmoker/FlowVoice/releases`.
