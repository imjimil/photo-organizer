"""Sample the library and cache Apple Vision OCR. Usage: sample.py --library DIR [--n 500]"""
import argparse, json, random, time
from pathlib import Path
from ocrmac import ocrmac

EXTS = {".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"}
CACHE = Path(__file__).parent / ".cache"

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--library", required=True)
    ap.add_argument("--n", type=int, default=500)
    a = ap.parse_args()
    root = Path(a.library).expanduser()
    files = sorted(p for p in root.rglob("*") if p.suffix.lower() in EXTS)
    random.Random(0).shuffle(files)
    files = sorted(files[: a.n])
    CACHE.mkdir(exist_ok=True)
    out, t0 = [], time.time()
    for p in files:
        lines = ocrmac.OCR(str(p), recognition_level="accurate").recognize()
        out.append({"rel": str(p.relative_to(root)), "ocr": "\n".join(l[0] for l in lines)})
    dt = (time.time() - t0) / max(len(files), 1)
    (CACHE / "sample.json").write_text(json.dumps({"root": str(root), "ocr_sec_per_img": dt, "items": out}, ensure_ascii=False))
    print(f"{len(out)} images, {dt:.3f}s/img OCR")

if __name__ == "__main__":
    main()
