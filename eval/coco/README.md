# Eval set 2: everyday photos (COCO)

2,000 photos from COCO val2017 (seed 2017) and 60 queries: objects, scenes, activities, counts, text in the
image and vague moods. Relevance comes from COCO's object labels and its five captions per photo
(`eval/bakeoff/make_coco.py` says exactly how), so it is objective, if literal.

- `queries.yaml`, `labels.jsonl`: the queries and their graded photos (2 = fully relevant, 1 = partly).
- `images.txt`: the photos, by COCO file name. They are not committed (each keeps its own Flickr license).
- `pets.jsonl`: which photos show a dog or a cat, for `opal-eval --pets`.
- `baseline.json`: the score to hold. Every ranking change must hold this and `eval/baseline.json`.

Rebuild and fetch:

    python3 eval/bakeoff/make_coco.py --ann <dir with instances_val2017.json, captions_val2017.json>
    python3 eval/bakeoff/make_coco.py --fetch <photo dir>
    opal-eval --library <photo dir> --db coco.db --models-dir <models> --eval-dir eval/coco --config eval/models.toml

Annotations: COCO Consortium, CC BY 4.0.
