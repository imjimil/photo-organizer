"""Eval set 2: 2,000 everyday photos from COCO val2017, 60 queries graded from COCO's object labels and captions.

Usage:
  make_coco.py --ann DIR [--out eval/coco]      write queries.yaml, labels.jsonl, images.txt from the annotations
  make_coco.py --fetch DIR [--out eval/coco]    download the photos images.txt names into DIR

DIR for --ann holds instances_val2017.json and captions_val2017.json (annotations_trainval2017.zip). Annotations
are CC BY 4.0; the photos keep their own Flickr licenses and are never committed, only their names.

Grading: a query names COCO categories (all must be in the photo, with a count if given) and/or caption words (a
regex). Gain 2 when every condition holds (words: in at least 2 of the photo's 5 captions); gain 1 when the
categories hold but the words show in only one caption, or (word-only queries) in one caption.
"""
import argparse, json, random, re, sys, urllib.request
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

N, SEED = 2000, 2017

# id, text, kind, categories ({name: count or None}), caption regex or None
Q = [
    # objects
    ("c01", "a dog", "object", {"dog": None}, None),
    ("c02", "my cat", "object", {"cat": None}, None),
    ("c03", "horses", "object", {"horse": None}, None),
    ("c04", "pizza", "object", {"pizza": None}, None),
    ("c05", "a bicycle", "object", {"bicycle": None}, None),
    ("c06", "laptop on a desk", "object", {"laptop": None}, r"\bdesk"),
    ("c07", "giraffes", "object", {"giraffe": None}, None),
    ("c08", "elephants", "object", {"elephant": None}, None),
    ("c09", "an airplane", "object", {"airplane": None}, None),
    ("c10", "a train", "object", {"train": None}, None),
    ("c11", "boats", "object", {"boat": None}, None),
    ("c12", "a teddy bear", "object", {"teddy bear": None}, None),
    ("c13", "cake", "object", {"cake": None}, None),
    ("c14", "umbrellas in the rain", "object", {"umbrella": None}, r"\brain"),
    ("c15", "a bowl of fruit", "object", {"bowl": None}, r"\bfruit|banana|apple|orange"),
    # scenes
    ("c16", "kitchen", "scene", {}, r"\bkitchen"),
    ("c17", "at the beach", "scene", {}, r"\bbeach|\bshore|\bocean"),
    ("c18", "snowy mountains", "scene", {}, r"\bsnow"),
    ("c19", "city street at night", "scene", {}, r"\bnight"),
    ("c20", "bathroom", "scene", {}, r"\bbathroom|\brestroom"),
    ("c21", "living room", "scene", {}, r"\bliving room"),
    ("c22", "in the park", "scene", {}, r"\bpark\b"),
    ("c23", "at the airport", "scene", {"airplane": None}, r"\bairport|runway|tarmac"),
    ("c24", "cows on a farm", "scene", {"cow": None}, r"\bfarm|pasture|field"),
    ("c25", "fruit market", "scene", {}, r"\bmarket|fruit stand|vendor"),
    ("c26", "bedroom", "scene", {"bed": None}, r"\bbedroom|\bbed\b"),
    ("c27", "a train station", "scene", {"train": None}, r"\bstation|platform"),
    # activities
    ("c28", "surfing", "activity", {"surfboard": None}, r"\bsurf"),
    ("c29", "skateboarding", "activity", {"skateboard": None}, r"\bskateboard"),
    ("c30", "skiing", "activity", {"skis": None}, r"\bski"),
    ("c31", "playing tennis", "activity", {"tennis racket": None}, r"\btennis"),
    ("c32", "baseball game", "activity", {"baseball bat": None}, r"\bbaseball|\bbatter|\bbat\b"),
    ("c33", "flying a kite", "activity", {"kite": None}, r"\bkite"),
    ("c34", "riding a motorcycle", "activity", {"motorcycle": None, "person": None}, r"\brid(e|es|ing)"),
    ("c35", "someone eating", "activity", {"person": None}, r"\beat(s|ing)?\b"),
    ("c36", "throwing a frisbee", "activity", {"frisbee": None}, r"\bfrisbee"),
    ("c37", "cooking dinner", "activity", {"person": None}, r"\bcook(s|ing)?\b|\bpreparing"),
    ("c38", "horseback riding", "activity", {"horse": None, "person": None}, r"\brid(e|es|ing)"),
    ("c39", "playing soccer", "activity", {"sports ball": None}, r"\bsoccer"),
    # counts
    ("c40", "two dogs", "count", {"dog": 2}, None),
    ("c41", "two cats", "count", {"cat": 2}, None),
    ("c42", "two giraffes", "count", {"giraffe": 2}, None),
    ("c43", "two zebras", "count", {"zebra": 2}, None),
    ("c44", "two people", "count", {"person": 2}, None),
    ("c45", "a person alone", "count", {"person": 1}, r"\b(a|one) (man|woman|person|boy|girl)\b"),
    ("c46", "three elephants", "count", {"elephant": 3}, None),
    ("c47", "a large group of people", "count", {"person": "5+"}, r"\bgroup|crowd|many people|lots of people"),
    # text in the image
    ("c48", "stop sign", "text", {"stop sign": None}, None),
    ("c49", "street sign", "text", {}, r"\bstreet sign|\bsigns?\b"),
    ("c50", "clock tower", "text", {"clock": None}, r"\btower"),
    ("c51", "a book", "text", {"book": None}, None),
    ("c52", "a bus with its route on the front", "text", {"bus": None}, None),
    ("c53", "parking meter", "text", {"parking meter": None}, None),
    # vague moods
    ("c54", "a lazy cat napping", "feeling", {"cat": None}, r"\bsleep|\bnap|\blay(s|ing)?\b|\blying|\bcurled"),
    ("c55", "a cozy afternoon on the couch", "feeling", {"couch": None}, r"\bcouch|sofa"),
    ("c56", "a peaceful lake", "feeling", {}, r"\blake|\bpond|calm water"),
    ("c57", "a busy city street", "feeling", {}, r"\bbusy|crowded|traffic"),
    ("c58", "a happy birthday", "feeling", {"cake": None}, r"\bbirthday|candle"),
    ("c59", "kids having fun", "feeling", {"person": None}, r"\b(child|children|kid|kids|boy|girl|boys|girls)\b"),
    ("c60", "a romantic dinner", "feeling", {"dining table": None, "wine glass": None}, None),
]


def grade(cats, words, have, caps):
    for name, count in cats.items():
        n = have.get(name, 0)
        if n == 0 or (count == "5+" and n < 5) or (isinstance(count, int) and n != count):
            return 0
    if not words:
        return 2
    hits = sum(bool(re.search(words, c, re.I)) for c in caps)
    if hits >= 2:
        return 2
    return 1 if hits == 1 else 0


def build(ann, out):
    inst = json.loads((ann / "instances_val2017.json").read_text())
    caps = json.loads((ann / "captions_val2017.json").read_text())
    cat_name = {c["id"]: c["name"] for c in inst["categories"]}
    files = {i["id"]: i["file_name"] for i in inst["images"]}
    have = {i: Counter() for i in files}
    for a in inst["annotations"]:
        if not a.get("iscrowd"):
            have[a["image_id"]][cat_name[a["category_id"]]] += 1
    captions = {i: [] for i in files}
    for c in caps["annotations"]:
        captions[c["image_id"]].append(c["caption"])
    chosen = sorted(random.Random(SEED).sample(sorted(files), N))
    out.mkdir(parents=True, exist_ok=True)
    (out / "images.txt").write_text("".join(files[i] + "\n" for i in chosen))
    # Pets ground truth: which of the photos show a dog or a cat (for `opal-eval --pets`).
    pets = [json.dumps({"rel_path": files[i], "dog": have[i]["dog"] > 0, "cat": have[i]["cat"] > 0}) + "\n" for i in chosen]
    (out / "pets.jsonl").write_text("".join(pets))
    labels, queries, thin = [], [], []
    for qid, text, kind, cats, words in Q:
        gains = {files[i]: g for i in chosen if (g := grade(cats, words, have[i], captions[i]))}
        if sum(g == 2 for g in gains.values()) < 3:
            thin.append(qid)
        queries.append(f"- id: {qid}\n  text: {json.dumps(text)}\n  kind: {kind}\n")
        labels += [json.dumps({"query_id": qid, "rel_path": p, "relevant": g}) + "\n" for p, g in sorted(gains.items())]
        print(f"{qid} {text!r:42} gain2={sum(g == 2 for g in gains.values()):4} gain1={sum(g == 1 for g in gains.values()):4}")
    (out / "queries.yaml").write_text("".join(queries))
    (out / "labels.jsonl").write_text("".join(labels))
    if thin:
        sys.exit(f"fewer than 3 fully relevant photos: {thin}")


def fetch(dest, out):
    dest.mkdir(parents=True, exist_ok=True)
    names = (out / "images.txt").read_text().split()

    def one(name):
        p = dest / name
        if not p.exists():
            urllib.request.urlretrieve(f"http://images.cocodataset.org/val2017/{name}", p)

    with ThreadPoolExecutor(8) as ex:
        list(ex.map(one, names))
    print(len(list(dest.glob("*.jpg"))), "photos in", dest)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--ann", type=Path)
    ap.add_argument("--fetch", type=Path)
    ap.add_argument("--out", type=Path, default=Path("eval/coco"))
    a = ap.parse_args()
    if a.ann:
        build(a.ann, a.out)
    if a.fetch:
        fetch(a.fetch, a.out)
