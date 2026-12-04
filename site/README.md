# The PinFold website

A static page: HTML and CSS, with no JavaScript on the home page. There is no build step and
no dependency. The home page (`index.html`, `home.css`) follows the Rabbit Creators identity
guide 1.1: Bitter for headings, Source Sans 3 for text, aubergine `#291B39`, pixel lavender
`#B4A6FD`, ear blush `#FCCBDE`, paper `#FAF7FD` and iris ink `#58429A`. The doc pages built
from `docs/` load `home.css` and add `docs.css`. Every URL is relative, so it works at a domain root and under the
project path on GitHub Pages. `CNAME` names the custom domain.

## Preview

```sh
python3 -m http.server -d site
```

Then open <http://localhost:8000/>.

## Rules

- Every claim and number comes from committed code or docs, with a link to where.
- No requests to anyone but this site: no CDNs, web fonts from elsewhere, analytics or cookies.
- Keep the page, without screenshots, under about 300 KB.

## Assets

- `img/session.webp` and `img/trust.webp` are captures of a real PinFold window, run from a
  temporary `HOME`, `XDG_RUNTIME_DIR`, `XDG_STATE_HOME` and `XDG_CONFIG_HOME`, scaled to
  1600 pixels wide with the window's rounded corners kept.
- `img/icon-32.png`, `img/apple-touch-icon.png` and `favicon.ico` come from
  `packaging/macos/AppIcon.icns` (`iconutil -c iconset`).
- `img/og.png`, the 1200×630 share image, is a screenshot of a page in the home page's type and
  colours with `img/session.webp` in it, taken with Playwright at device scale 1.
- `img/rabbit-creators-{64,128,256}.png` are the Rabbit Creators pixel bunny avatar from the
  identity guide, scaled down with Lanczos.
- `fonts/bitter-latin-600-normal.woff2` and `fonts/source-sans-3-latin-{400,600}-normal.woff2`
  are the Latin subsets from Fontsource 5.2.5 (`@fontsource/bitter`, `@fontsource/source-sans-3`),
  under the SIL Open Font License 1.1 in `fonts/OFL-Bitter.txt` and `fonts/OFL-SourceSans3.txt`.
- `fonts/jetbrains-mono-subset.woff2` is the bundled
  `crates/pinfold-render/fonts/JetBrainsMono-Regular.ttf`, cut to the characters the page
  uses. It stays under the SIL Open Font License 1.1 in `fonts/OFL-JetBrainsMono.txt`, which declares no
  reserved font name. Regenerate it with [fontTools](https://github.com/fonttools/fonttools):

```sh
pyftsubset crates/pinfold-render/fonts/JetBrainsMono-Regular.ttf \
  --unicodes="U+0020-007E,U+00A0-00FF,U+2010-2027,U+2030-203A,U+2190-2199,U+21E7,U+2212,U+2264-2265,U+2303,U+2318,U+2325,U+23CE,U+2500-259F,U+25A0-25FF,U+2713,U+2715,U+276F" \
  --layout-features='' --no-hinting --desubroutinize --flavor=woff2 \
  --output-file=site/fonts/jetbrains-mono-subset.woff2
```
