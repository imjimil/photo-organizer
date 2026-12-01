"""Embed the sample with each candidate model (cached), then score retrieval configs.
Usage: run_candidates.py embed | score"""
import json, math, re, sqlite3, sys, time, itertools
from pathlib import Path
import numpy as np, yaml, torch
from PIL import Image

HERE = Path(__file__).parent; CACHE = HERE / ".cache"; EVAL = HERE.parent
S = json.load(open(CACHE / "sample.json")); ROOT = Path(S["root"]); ITEMS = S["items"]
QUERIES = yaml.safe_load(open(EVAL / "queries.yaml"))
DEV = "mps"
TEXT_MODELS = {"qwen3-0.6b": "Qwen/Qwen3-Embedding-0.6B", "gemma-300m": "onnx-community/embeddinggemma-300m-ONNX"}
IMAGE_MODELS = {"siglip2-base": "google/siglip2-base-patch16-384", "siglip2-so400m": "google/siglip2-so400m-patch16-384", "clip-b32": "openai/clip-vit-base-patch32"}
INSTR = "Instruct: Given a life moment, feeling or phrase, retrieve quotes and posts that speak to it\nQuery: "

def qtext(q): return q["text"].replace('"', "")

def embed_onnx_gemma(repo):
    import onnxruntime as ort
    from huggingface_hub import snapshot_download
    from tokenizers import Tokenizer
    d = Path(snapshot_download(repo, allow_patterns=["onnx/model.onnx", "onnx/model.onnx_data", "tokenizer.json"]))
    tok = Tokenizer.from_file(str(d / "tokenizer.json")); tok.enable_truncation(512)
    sess = ort.InferenceSession(str(d / "onnx/model.onnx"), providers=["CPUExecutionProvider"])
    def enc(texts):
        out = []
        for t in texts:
            e = tok.encode(t); ids = np.array([e.ids], dtype=np.int64); m = np.ones_like(ids)
            out.append(sess.run(["sentence_embedding"], {"input_ids": ids, "attention_mask": m})[0][0])
        v = np.array(out); return v / np.linalg.norm(v, axis=1, keepdims=True)
    t0 = time.time(); D = enc(["title: none | text: " + (it["ocr"] or " ") for it in ITEMS]); dt = (time.time() - t0) / len(ITEMS)
    Q = enc(["task: search result | query: " + qtext(q) for q in QUERIES])
    return D, Q, dt

def embed_text(key, repo):
    if key == "gemma-300m": return embed_onnx_gemma(repo)
    from sentence_transformers import SentenceTransformer
    m = SentenceTransformer(repo, device=DEV, model_kwargs={"torch_dtype": torch.float16})
    docs = [it["ocr"] or " " for it in ITEMS]
    kw = {} if key.startswith("qwen") else {"prompt_name": "document"}
    t0 = time.time(); D = m.encode(docs, batch_size=8, normalize_embeddings=True, **kw); dt = (time.time() - t0) / len(docs)
    if key.startswith("qwen"): Q = m.encode([INSTR + qtext(q) for q in QUERIES], normalize_embeddings=True)
    else: Q = m.encode([qtext(q) for q in QUERIES], prompt_name="query", normalize_embeddings=True)
    return D, Q, dt

def feats(o): return o if torch.is_tensor(o) else o.pooler_output

def embed_image(key, repo):
    from transformers import AutoModel, AutoProcessor
    m = AutoModel.from_pretrained(repo, torch_dtype=torch.float16).to(DEV).eval(); p = AutoProcessor.from_pretrained(repo)
    vecs, t0 = [], time.time()
    for i in range(0, len(ITEMS), 16):
        ims = [Image.open(ROOT / it["rel"]).convert("RGB") for it in ITEMS[i:i + 16]]
        with torch.no_grad(): v = feats(m.get_image_features(**p(images=ims, return_tensors="pt").to(DEV, torch.float16)))
        vecs.append(torch.nn.functional.normalize(v.float(), dim=-1).cpu().numpy())
    dt = (time.time() - t0) / len(ITEMS)
    kw = {"padding": "max_length", "max_length": 64} if "siglip" in repo else {"padding": True}
    with torch.no_grad():
        t = feats(m.get_text_features(**p(text=[qtext(q).lower() for q in QUERIES], return_tensors="pt", truncation=True, **kw).to(DEV)))
    return np.concatenate(vecs), torch.nn.functional.normalize(t.float(), dim=-1).cpu().numpy(), dt

def embed():
    timing = json.loads((CACHE / "timing.json").read_text()) if (CACHE / "timing.json").exists() else {}
    for kind, models, fn in (("text", TEXT_MODELS, embed_text), ("image", IMAGE_MODELS, embed_image)):
        for key, repo in models.items():
            if (CACHE / f"{key}.npz").exists(): continue
            try:
                D, Q, dt = fn(key, repo); np.savez(CACHE / f"{key}.npz", D=D, Q=Q); timing[key] = dt
                print(f"{key}: {dt*1000:.1f} ms/item")
            except Exception as e: print(f"{key}: FAILED {type(e).__name__}: {str(e)[:200]}")
            (CACHE / "timing.json").write_text(json.dumps(timing, indent=1))
            torch.mps.empty_cache()

# ---------- scoring ----------
def labels():
    g = {}
    for l in open(EVAL / "labels.jsonl"):
        r = json.loads(l); g.setdefault(r["query_id"], {})[r["rel_path"]] = r["relevant"]
    return g

def fts_rank(q):
    con = sqlite3.connect(":memory:"); con.execute("create virtual table f using fts5(i unindexed, t, tokenize='trigram')")
    con.executemany("insert into f values(?,?)", [(i, it["ocr"]) for i, it in enumerate(ITEMS)])
    phrases = re.findall(r'"([^"]+)"', q["text"]); words = [w for w in re.sub(r'"[^"]*"', " ", q["text"]).split() if len(w) >= 3]
    terms = ['"%s"' % p.replace('"', '""') for p in phrases] or ['"%s"' % w for w in words]
    if not terms: return []
    expr = (" AND " if phrases else " OR ").join(terms)
    return [r[0] for r in con.execute("select i from f where f match ? order by bm25(f) limit 100", (expr,))]

def vec_rank(key, qi, has_text_only=False):
    z = np.load(CACHE / f"{key}.npz"); s = z["D"] @ z["Q"][qi]
    order = np.argsort(-s)
    if has_text_only: order = [i for i in order if ITEMS[i]["ocr"].strip()]
    return list(order[:100])

def rrf(lists, k=60):
    sc = {}
    for w, L in lists:
        for r, i in enumerate(L, 1): sc[i] = sc.get(i, 0) + w / (k + r)
    return [i for i, _ in sorted(sc.items(), key=lambda x: -x[1])]

def metrics(ranked, gains):
    rel = [ITEMS[i]["rel"] for i in ranked]
    dcg = sum((2 ** gains.get(r, 0) - 1) / math.log2(n + 2) for n, r in enumerate(rel[:10]))
    ideal = sorted(gains.values(), reverse=True)[:10]
    idcg = sum((2 ** g - 1) / math.log2(n + 2) for n, g in enumerate(ideal)) or 1
    relevant = {r for r, g in gains.items() if g >= 1}
    rec = len(relevant & set(rel[:20])) / max(len(relevant), 1)
    mrr = next((1 / (n + 1) for n, r in enumerate(rel) if r in relevant), 0)
    return dcg / idcg, rec, mrr

def evaluate(rank_fn):
    G = labels(); res = [metrics(rank_fn(qi, q), G[q["id"]]) for qi, q in enumerate(QUERIES)]
    return tuple(float(np.mean([r[j] for r in res])) for j in range(3)), res

def score():
    have = lambda k: (CACHE / f"{k}.npz").exists()
    T = [k for k in TEXT_MODELS if have(k)]; I = [k for k in IMAGE_MODELS if have(k)]
    rows = [("fts only", evaluate(lambda qi, q: fts_rank(q))[0])]
    rows += [(f"text:{t}", evaluate(lambda qi, q, t=t: vec_rank(t, qi, True))[0]) for t in T]
    rows += [(f"image:{i}", evaluate(lambda qi, q, i=i: vec_rank(i, qi))[0]) for i in I]
    best = None
    for t, i in itertools.product(T, I):
        for wf, wt, wi in itertools.product((0, 0.5, 1.0), (1.0, 1.5), (0, 0.25, 0.5, 1.0)):
            m, per = evaluate(lambda qi, q: rrf([(wf, fts_rank(q)), (wt, vec_rank(t, qi, True)), (wi, vec_rank(i, qi))]))
            rows.append((f"rrf {t}+{i} w=({wf},{wt},{wi})", m))
            if best is None or m[0] > best[1][0]: best = ((t, i, wf, wt, wi), m, per)
    rows.sort(key=lambda r: -r[1][0])
    timing = json.loads((CACHE / "timing.json").read_text())
    out = {"rows": [(n, *m) for n, m in rows], "best": best[0], "best_metrics": best[1],
           "best_per_query": {q["id"]: best[2][n] for n, q in enumerate(QUERIES)}, "timing": timing, "ocr": S["ocr_sec_per_img"]}
    (CACHE / "scores.json").write_text(json.dumps(out, indent=1, default=float))
    for n, a, b, c in out["rows"][:25]: print(f"{a:.3f} {b:.3f} {c:.3f}  {n}")
    print("single:", [(n, round(m[0], 3)) for n, m in rows if not n.startswith("rrf")])

if __name__ == "__main__":
    {"embed": embed, "score": score}[sys.argv[1]]()
