# DriVon's website

One page, plain HTML, CSS and JavaScript. Nothing to build or install.

`config.js` holds the version and the download address. The address always gives
the newest release, so a new version only needs its number and size changed.

To look at it on your PC, open `index.html` in a browser.

## See the downloads

Open `/stats/` on the site. It adds up GitHub's own download count of the
installer in every release. It works while the repository is public.
`api/downloads.mjs` in the main folder asks GitHub, and Vercel keeps the answer
for five minutes, so visitors don't run into GitHub's hourly limit.

## Put it online with Vercel

1. Make sure the download address in `config.js` opens in a private browser
   window without signing in. A private repository's releases do not.
2. Sign in at https://vercel.com with GitHub, choose **Add New**, **Project**,
   and import `drivon`.
3. Leave the settings as they are. `vercel.json` in the main folder tells Vercel
   to serve this folder and build nothing.
4. Choose **Deploy**. The site gets an address ending in `.vercel.app`.

Vercel then updates the site at every push to `main`. A domain of your own goes
in the project's **Settings**, **Domains**.

For a picture when the link is shared, change `assets/share.png` in
`index.html` to its full address, such as `https://your-site/assets/share.png`.

The typeface is [Onest](https://github.com/googlefonts/onest), under the
licence in `assets/onest-LICENSE.txt`.
