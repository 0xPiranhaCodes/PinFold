# Website

The website is the static files in `site/`. GitHub Pages serves them from
`.github/workflows/pages.yml`, with GitHub Actions as the Pages source.

## Checks

Every pull request that touches `site/` runs `.github/scripts/check-site.py`, which fails if:

- a link or asset in an HTML or CSS file does not resolve to a file inside `site/`;
- a `#fragment` names no `id` on its page;
- a path starts with `/`, which breaks while the site lives under `/pinfold.sh/`. `404.html`
  is the exception: Pages serves it at any missing path, where only a root-relative path
  works, so it inlines its CSS and links home with `/`, which only works once the custom
  domain is live;
- anything but an `<a>` link or `<link rel="canonical">` points at another origin, so a page
  makes no third-party request.

It also prints the site's total size.

`docs/configuration.md` is the configuration reference's single source of truth.
`site/configuration.html` is built from it, and the doc pages the home page links
(`known-issues.html`, `rewind.html`, `api.html` and `threat-model.html`, listed in `PAGES` in
`.github/scripts/build-config-page.py`) from their files in `docs/`, so a reader stays on the
site. A link between them stays on the site; any other link goes to GitHub. None is committed: the workflow builds it from
the commit it checks or deploys, so two merges cannot leave a stale copy. Build it before you
check the site or open it locally, from the repository root:

```sh
python3 .github/scripts/build-config-page.py
python3 .github/scripts/check-site.py site
python3 -B -m unittest discover -s .github/scripts
```

## Deploy

A push to `main` that touches `site/` checks the site, builds `configuration.html`, uploads it with
`actions/upload-pages-artifact` and deploys it with `actions/deploy-pages` in the
`github-pages` environment. Only the deploy job can write, and only to Pages. Deploys queue
one at a time and none is cancelled midway. Without a `site/` directory the workflow checks
nothing and deploys nothing. It cannot be started by hand (#108): to redeploy, merge a change
to `site/`.

The site is served at <https://pinfold.rabbitcreator.com/>.

## Custom domain

The site is served at `pinfold.rabbitcreator.com`, set up on 2026-12-04. The maintainer owns
`rabbitcreator.com`, whose DNS is at Squarespace. The setup:

1. At the DNS provider, one record:

   ```text
   pinfold.rabbitcreator.com.  CNAME  rabbit-creators.github.io.
   ```

2. Once it resolves, set the domain on the repository. `site/CNAME` records it too, but with
   GitHub Actions as the source Pages ignores that file, so this step is what sets it:

   ```sh
   gh api -X PUT repos/Rabbit-Creators/PinFold/pages -f cname=pinfold.rabbitcreator.com
   ```

3. Once GitHub has issued the certificate, enforce HTTPS:

   ```sh
   gh api -X PUT repos/Rabbit-Creators/PinFold/pages -F https_enforced=true
   ```

Verifying the domain for the organization (Settings > Pages > Add a domain) stops another
GitHub account from claiming it if Pages is ever turned off while the DNS record remains.

The site uses relative paths, so it works both under `/PinFold/` on github.io and at the root
of the custom domain.
