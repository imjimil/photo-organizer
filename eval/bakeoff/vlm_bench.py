"""Measure Tier 2 enrichment throughput with llama-server (OpenAI API, JSON-schema constrained).
Usage: vlm_bench.py MODEL.gguf MMPROJ.gguf LABEL [N]"""
import base64, io, json, subprocess, sys, time, urllib.request
from pathlib import Path
from PIL import Image

HERE = Path(__file__).parent; CACHE = HERE / ".cache"
S = json.load(open(CACHE / "sample.json")); ROOT = Path(S["root"])
SCHEMA = {"type": "object", "required": ["text", "author", "themes", "emotions", "situations", "visual_mood", "summary"], "properties": {
    "text": {"type": "string"}, "author": {"type": ["string", "null"]},
    "themes": {"type": "array", "items": {"type": "string"}, "maxItems": 6},
    "emotions": {"type": "array", "items": {"type": "string"}, "maxItems": 5},
    "situations": {"type": "array", "items": {"type": "string"}, "maxItems": 5},
    "visual_mood": {"type": "string"}, "summary": {"type": "string"}}}
PROMPT = ("You catalogue a personal library of saved quotes and mood images. Read this image and return JSON: "
          "text (verbatim quote text, empty if none), author (if visible), themes, emotions it evokes, "
          "situations (life moments when someone would reach for it, e.g. 'after losing a parent'), "
          "visual_mood (look and feel), summary (one sentence on what it says).")

def b64(p):
    im = Image.open(p).convert("RGB"); im.thumbnail((768, 768))
    buf = io.BytesIO(); im.save(buf, "JPEG", quality=90); return base64.b64encode(buf.getvalue()).decode()

def main():
    model, mmproj, label = sys.argv[1:4]; n = int(sys.argv[4]) if len(sys.argv) > 4 else 30
    srv = subprocess.Popen(["llama-server", "-m", model, "--mmproj", mmproj, "--port", "8089", "-c", "8192", "-ngl", "99", "--log-disable"],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(240):
            try: urllib.request.urlopen("http://127.0.0.1:8089/health"); break
            except Exception: time.sleep(1)
        items = S["items"][:n]; outs, t0 = [], time.time()
        for it in items:
            body = {"messages": [{"role": "user", "content": [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + b64(ROOT / it["rel"])}}, {"type": "text", "text": PROMPT}]}],
                    "temperature": 0.2, "max_tokens": 400, "response_format": {"type": "json_schema", "json_schema": {"schema": SCHEMA}}}
            req = urllib.request.Request("http://127.0.0.1:8089/v1/chat/completions", json.dumps(body).encode(), {"Content-Type": "application/json"})
            r = json.load(urllib.request.urlopen(req, timeout=600))
            outs.append({"rel": it["rel"], "json": r["choices"][0]["message"]["content"], "tokens": r["usage"]["completion_tokens"]})
        dt = (time.time() - t0) / len(items)
        (CACHE / f"vlm_{label}.json").write_text(json.dumps({"sec_per_img": dt, "outputs": outs}, ensure_ascii=False, indent=1))
        ok = sum(1 for o in outs if json.loads(o["json"]))
        print(f"{label}: {dt:.2f}s/img, {ok}/{len(outs)} valid JSON, 5000 imgs ≈ {dt*5000/3600:.1f} h")
    finally:
        srv.terminate()

if __name__ == "__main__":
    main()
