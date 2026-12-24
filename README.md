# WuWa Bridge — website

Source of the public site at **<https://nacreousdawn596.github.io/Wuwa-Bridge/>**.

This lives on the orphan `gh-pages` branch, separate from the Rust application on
`master`. Everything here is plain static HTML, CSS and JavaScript — no build step,
no framework, no analytics, no dependencies beyond the Google Fonts stylesheet
(Cormorant Garamond, Manrope, JetBrains Mono). The site is a wuthering-tide theme
for the project: deep abyss navy, a drifting starfield canvas, luminous cyan and
pale gold, serif display type and glassy panels.

## Pages

| File | What it is |
| --- | --- |
| `index.html` | Landing page — the pitch, the input-flow pipeline, feature grid, preview gallery with lightbox, default controls, quick start, FAQ teaser, footer. |
| `docs.html` | Field manual: requirements, permissions (udev rules + NixOS), install, first run, controls & chords, profiles, `wuwa-probe` CLI, troubleshooting, safety, further reading. Anchors: `#requirements`, `#permissions`, `#install`, `#first-run`, `#controls`, `#profiles`, `#cli`, `#troubleshooting`, `#safety`, `#more`. |
| `faq.html` | 30 questions in five groups (basics, input, permissions, profiles, troubleshooting) with expand/collapse-all and jump chips. |
| `404.html` | "Lost in the fog." — served by GitHub Pages for missing paths. Uses absolute `/Wuwa-Bridge/…` URLs so it works at any depth. |
| `robots.txt`, `sitemap.xml` | Search-engine hints. |
| `.nojekyll` | Serve files as-is (no Jekyll processing). |

Supporting assets:

- `assets/css/style.css` — the whole design system (theme tokens, header, hero,
  sections, docs layout, accordions, lightbox, responsive rules, reduced-motion
  support).
- `assets/js/site.js` — header state, scroll progress, mobile nav, starfield canvas,
  scroll-reveal observer, feature pointer glow, copy buttons, gallery lightbox with
  keyboard support, FAQ expand/collapse, docs table-of-contents scroll spy.
- `assets/img/emblem.svg`, `assets/img/favicon.svg`, `assets/img/og.png`
  (1200×630 social card).
- `assets/screenshots/*.png` — the six UI previews shown in the gallery
  (`dashboard` and `logs` 1600×800; `controls`, `mouse`, `movement`, `tester`
  1440×900).

## About the previews

**The gallery images are rendered HTML mockups, not captures of a real desktop
session.** They are drawn in `tools/mockups/` from the actual egui theme constants
in `src/app/widgets.rs` on `master` — the same palette, widget metrics, page
labels, status rows, log strings, default bindings and layout order. The gallery
says so on the page, and the site links to the project's testing notes for real
hardware verification status.

Each mockup is a static HTML page (`dashboard.html`, `controls.html`, …) sharing
`tools/mockups/app.css`; `og.html` is the social card. To re-render them:

```sh
# needs Google Chrome / Chromium with headless mode (fonts for og.html load from Google Fonts)
CHROME=/path/to/google-chrome ./tools/mockups/render.sh
```

The script writes the PNGs into `assets/screenshots/` and `assets/img/og.png`.
When the app's UI changes on `master`, update the matching mockup page and
re-render — keep the "rendered mockups" wording in `index.html` accurate.

## Preview locally

```sh
python3 -m http.server 8000
# open http://localhost:8000/
```

`404.html` references `/Wuwa-Bridge/...` absolutely, so it only resolves when the
site is served under that prefix (as on GitHub Pages). Use `index.html`,
`docs.html` and `faq.html` directly for local checks.

## Deployment

The branch is deployed by `.github/workflows/pages.yml` on every push to
`gh-pages` (or manually via *workflow_dispatch*): it uploads the branch root as a
Pages artifact with `actions/upload-pages-artifact@v3` and deploys with
`actions/deploy-pages@v4`.

One-time repository setting: **Settings → Pages → Build and deployment → Source:
GitHub Actions**. The site's URLs assume the project-page path
`/Wuwa-Bridge/`, matching the repository name.

## Keeping it honest

- The docs and FAQ describe the same app as `README.md` and `docs/*.md` on
  `master`; when behaviour changes (bindings, chords, CLI flags), update both.
- No metrics, tracking pixels, cookies or third-party scripts are included — only
  the Google Fonts `<link>`.
- The project is an unofficial fan project, not affiliated with Kuro Games;
  *Wuthering Waves* is a trademark of its owners. Code is MIT licensed.
