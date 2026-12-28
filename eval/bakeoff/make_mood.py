"""The mood set: turns rankings into a page to grade by hand, and the grades into eval/mood/labels.jsonl.

    python3 eval/bakeoff/make_mood.py --page OUT_DIR --photos DIR [--photos DIR] POOL.jsonl [POOL.jsonl ...]
    python3 eval/bakeoff/make_mood.py --labels GRADES.json

A pool is what `opal-eval --pool` writes. The page shows every pooled photo once per query, shuffled, and never
says which ranking found it. Needs macOS (`sips` makes the smaller copies)."""
import argparse, json, random, subprocess
from pathlib import Path

ROOT = Path(__file__).parents[2]


def merge(pools):
    """[(query_id, text, rel_path)], each photo once per query: queries in order, photos shuffled within."""
    texts, photos = {}, {}
    for pool in pools:
        for r in pool:
            texts[r["query_id"]] = r["text"]
            photos.setdefault(r["query_id"], set()).add(r["rel_path"])
    rng = random.Random(2026)
    out = []
    for q in sorted(texts):
        some = sorted(photos[q])
        rng.shuffle(some)
        out += [(q, texts[q], p) for p in some]
    return out


def page(out, roots, items):
    (out / "photos").mkdir(parents=True, exist_ok=True)
    small = {}
    for _, _, rel in items:
        if rel in small:
            continue
        src = next((r / rel for r in roots if (r / rel).exists()), None)
        assert src, f"{rel} is in none of the photo folders"
        small[rel] = f"photos/{len(small)}.jpg"
        subprocess.run(["sips", "-s", "format", "jpeg", "-Z", "1000", str(src), "--out", str(out / small[rel])], check=True, capture_output=True)
    data = [{"q": q, "text": t, "rel": p, "src": small[p]} for q, t, p in items]
    html = (Path(__file__).with_name("mood_page.html")).read_text()
    (out / "index.html").write_text(html.replace("/*DATA*/[]", json.dumps(data).replace("</", "<\\/")))
    print(f"{len(items)} photos to grade: open {out / 'index.html'}")


def labels(grades):
    lines = [json.dumps({"query_id": g["q"], "rel_path": g["rel"], "relevant": g["grade"]}) for g in grades if g["grade"] in (0, 1, 2)]
    (ROOT / "eval/mood/labels.jsonl").write_text("\n".join(lines) + "\n")
    print(f"{len(lines)} grades written")


def check():
    row = lambda q, p: {"query_id": q, "text": q.upper(), "rel_path": p}
    got = merge([[row("a", "1"), row("a", "2"), row("b", "1")], [row("a", "2"), row("a", "3")]])
    assert sorted(got) == [("a", "A", "1"), ("a", "A", "2"), ("a", "A", "3"), ("b", "B", "1")]
    assert got == merge([[row("a", "3"), row("a", "2")], [row("b", "1"), row("a", "1")]]), "the order must not tell the rankings apart"


if __name__ == "__main__":
    check()
    ap = argparse.ArgumentParser()
    ap.add_argument("--page", type=Path)
    ap.add_argument("--photos", type=Path, action="append", default=[])
    ap.add_argument("--labels", type=Path)
    ap.add_argument("pools", type=Path, nargs="*")
    a = ap.parse_args()
    if a.labels:
        labels(json.loads(a.labels.read_text()))
    elif a.page and a.pools:
        page(a.page, a.photos, merge([[json.loads(l) for l in p.read_text().splitlines()] for p in a.pools]))
    else:
        ap.error("give --page with pools, or --labels")
