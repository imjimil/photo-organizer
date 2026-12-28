# The website and its live demo

The site is `opal/` in the `imjimil/imjimil.github.io` repo. Its three app windows are the real frontend, built
with `--mode site` over 206 sample photos (Unsplash, public-domain quotes) in `opal/demo/`. What it shows was
found by the real engine beforehand; `frontend/src/site/` answers from that. Never put anyone's own photos there.

After a UI change (the site repo beside this one, served on port 5180):

```sh
npm run build:site --prefix frontend
rm -rf ../imjimil.github.io/opal/demo/assets && cp -R frontend/dist-site/ ../imjimil.github.io/opal/demo/
python3 -m http.server 5180 --bind 127.0.0.1 --directory ../imjimil.github.io &
node design/site/shots.mjs <chrome-headless-shell> http://127.0.0.1:5180/opal/ ../imjimil.github.io/opal
```

The last line retakes every picture and the phone film on the site, and the store screenshots in `design/store/`.

To change the photos (`design/site/plan.json`: names, dates, places) or the searches (`queries.txt`):

```sh
cargo run --release -p opal-core --example site_demo -- <photos> design/site/plan.json design/site/queries.txt <models> <work>
node design/site/data.mjs <photos> <work> ../imjimil.github.io/opal/demo
```

The demo answers sentences in `queries.txt` exactly as Opal does; for others it combines the answers to their words.
