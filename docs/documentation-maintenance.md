# Documentation maintenance

The public manual lives in `docs/manual/` (English) and
`website/i18n/zh-Hans/docusaurus-plugin-content-docs/current/` (Simplified Chinese).
Both locales describe the same released behavior. Keep page IDs, routes, examples,
warnings and navigation aligned. The locale checker verifies structure and command
blocks; a human semantic review is still necessary.

Only these manual directories are published. Architecture, protocols, ADRs,
security reviews and release runbooks remain outside the website content root.
The Biulight blog owns the product portal, not another copy of this manual.

## Portable links and image assets

Keep internal manual links as relative Markdown paths (for example `support.md`
or `../guides/recovery.md`) and keep each locale homepage at `index.md` with
`slug: /`. Downstream multi-product Biulight documentation builds mirror the
Simplified Chinese manual directly from `main` under a product subpath; relative
links and a predictable root slug allow embedding without rewriting page bodies.

If the manual adds image assets, place them under
`website/static/img/age-plugin-phone/` and reference them as
`/img/age-plugin-phone/...` rather than placing files directly in
`website/static/img/`. Namespacing images by product avoids filename collisions
when multiple product manuals are combined into a shared static asset tree.

## Local checks

With Node.js 22+ and pnpm 11.7.0, run from `website/`:

```sh
pnpm install --frozen-lockfile
pnpm check:locales
pnpm typecheck
pnpm build
pnpm serve
```

The site uses `/age-plugin-phone/` for English and `/age-plugin-phone/zh-Hans/`
for Chinese. Builds reject broken internal links. Inspect both homepages, a quick
start, the command reference, language switching and mobile navigation.

## Publication

The Documentation workflow builds pull requests and publishes `main` through
GitHub Pages. Enable Pages with **GitHub Actions** as its build source before the
first deployment. A manual dispatch from another branch builds but never deploys.
The intended URLs are `https://biulight.github.io/age-plugin-phone/` and its
`zh-Hans/` counterpart. Verify the deployed URLs before changing the blog portal
from repository-manual links to hosted links. Do not claim a site is live from a
successful local build alone.

Maintain the usual hardware inventory on the support page in both languages. Update it when devices change. Document release-specific limitations that affect installation, upgrade or recovery. Routine device test results can stay with the release decision.

Keep existing quickstart/recovery Markdown paths and their section anchors;
each now has a notice directing current users to the new manual. Do not rewrite
historical acceptance claims or immutable release bodies to appear current.

## Optional server deployment

Like Shine, the workflow can deploy the same build to GitHub Pages and an SSH
server. Pages remains enabled. Server deployment runs only for `main` when the
repository variable `SERVER_DEPLOY_ENABLED` is exactly `true`.

Configure the `docs-server` GitHub environment before enabling this variable:

| Kind | Name | Purpose |
| --- | --- | --- |
| Variable | `SERVER_HOST` | SSH hostname or IP address |
| Variable | `SERVER_USER` | SSH login user |
| Variable | `SERVER_PORT` | SSH port; defaults to `22` |
| Variable | `SERVER_PATH` | Dedicated absolute directory for this site's build |
| Variable | `SERVER_URL` | Optional public URL shown in the deployment record |
| Secret | `SERVER_SSH_KEY` | SSH private key authorized for this deployment |
| Secret | `SERVER_KNOWN_HOSTS` | Previously verified server host-key entries |

The server must serve this directory under `/age-plugin-phone/`; the Chinese
manual uses `/age-plugin-phone/zh-Hans/`. GitHub Pages remains the canonical
site. Verify both locales at the server URL after deployment.

Deployment uses `rsync --delete-delay`: files absent from the build are removed
from `SERVER_PATH`. Use a dedicated directory and a restricted SSH account;
never point it at the shared web root or another product's directory. Keep
private hostnames, credentials and server paths in GitHub configuration.
