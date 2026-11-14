# Material Mic site

A small static site (no build). Host the `site` folder on Cloudflare Pages or Vercel
(build command: none, output directory: `site`).

- `/` the landing page with the download button.
- `/p#<offer>` where the PC's QR code leads. The phone's app claims this address (Android App Links,
  checked with `/.well-known/assetlinks.json`, which holds the app's signing certificate), so with
  the app installed the camera opens it directly. Without it, or if the browser gets the link first,
  the page offers the app or sends the person to the download page. Change `releases` in `p/index.html`
  to the Play Store link when there is one.
- The address the PC draws is `LINK_BASE` in `windows-receiver/src/qrpair.rs`; if the site is hosted
  under another name, change it there and in the app's intent filter.
