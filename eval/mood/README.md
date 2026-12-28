# Eval set 3: how a search feels

24 searches for a feeling, on the everyday photos (eval set 2) and the quote photos (eval set 1) together. No label
says what a photo feels like, so a person grades it: the ten best of each ranking are pooled, shuffled and graded
without saying which ranking found them. 2 = yes, that feeling; 1 = close; 0 = no.

`f01` to `f08` were looked at while the moods were written. Judge a ranking by `f09` to `f24`.

    opal-eval --library <both folders in one> --db mood.db --models-dir <models> --eval-dir eval/mood --config <ranking> --pool a.jsonl
    python3 eval/bakeoff/make_mood.py --page <out dir> --photos <photos> --photos <quotes> a.jsonl b.jsonl
    python3 eval/bakeoff/make_mood.py --labels ~/Downloads/opal-mood-grades.json

`make_mood.py --page` asks only about photos in the pools. A photo nobody graded counts as 0, so a new ranking needs its new photos graded before its score is fair.
