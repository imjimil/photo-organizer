# Eval set 3: how a search feels

24 searches for a feeling, on the everyday photos (eval set 2) and the quote photos (eval set 1) together. No label
says what a photo feels like, so a person grades it: the ten best of each ranking are pooled, shuffled and graded
without saying which ranking found them. 2 = yes, that feeling; 1 = close; 0 = no.

`f01` to `f08` were looked at while the moods were written. Judge a ranking by `f09` to `f24`.

    opal-eval --library <both folders in one> --db mood.db --models-dir <models> --eval-dir eval/mood --config <ranking> --pool a.jsonl
    python3 eval/bakeoff/make_mood.py --page <out dir> --photos <photos> --photos <quotes> a.jsonl b.jsonl
    python3 eval/bakeoff/make_mood.py --labels ~/Downloads/opal-mood-grades.json

`make_mood.py --page` asks only about photos in the pools. A photo nobody graded counts as 0, so a new ranking needs its new photos graded before its score is fair.

`labels.jsonl` holds one person's grades of their own photos, so it stays out of git; `baseline.json` has the scores.

## Results, 2026-12-27 (393 grades, nDCG@10)

| Ranking | All 24 | f09–f24 | Top ten graded "yes" (f09–f24) |
|---|---|---|---|
| Before | 0.622 | 0.593 | 45% |
| New scale, no moods | 0.754 | 0.748 | 59% |
| **New scale and moods** | **0.785** | **0.797** | **62%** |

On f09–f24 the new ranking beats the old by 0.204 (95% interval 0.102 to 0.312; the target was 0.10). The moods' own
share, 0.049, is not settled by 16 searches (−0.013 to 0.121). Weakest: "proud but so tired" (0.41), "lonely night in
the city" (0.49, unchanged) and "laughing until it hurts" (0.53, was 0.07). Nothing was tuned to these grades.
