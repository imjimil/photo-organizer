"""Writes eval/queries.yaml + eval/labels.jsonl from hand judgments over the full demo corpus (index -> gain)."""
import json, yaml
from pathlib import Path
items = json.load(open(".cache/sample.json"))["items"]
R = lambda i: items[i]["rel"]
two = lambda *ix: {i: 2 for i in ix}
one = lambda *ix: {i: 1 for i in ix}
Q = [
 ("q01","taking a morning jog after your loved one passes away","moment",{**two(73,71,74),**one(66,67,64,68,69,136,138,72,168,147)}),
 ("q02","moving to a new country and missing home","moment",{**two(40,44),**one(43,45,46,41,48,145)}),
 ("q03",'"the grief stays and we grow"',"exact",two(71)),
 ("q04","feeling lonely even when around people","feeling",{**two(0,181),**one(6,200,198,179,178)}),
 ("q05","texting my little brother that I love him","moment",{**two(119,115,110),**one(113,114,117,118,109,111)}),
 ("q06","hope that things will get better","feeling",{**two(147,136,138),**one(73,188,143,190,142)}),
 ("q07","anxious at 3am overthinking everything","moment",{**two(136,135),**one(140,190,194,7)}),
 ("q08","orpheus look back","exact",{**two(162,220,227,233,237,215,229,230),**one(223,207)}),
 ("q09","words can't express what I feel","feeling",{**two(81,201,198,202,179,196,203,204,197,199),**one(200)}),
 ("q10","loving someone who doesn't love you back","moment",{**two(4,183),**one(153,178,245,243,1,184)}),
 ("q11","PRESTO card discounts Toronto","exact",{**two(*range(8,18)),**one(*range(18,28))}),
 ("q12","finding god in everyday people","feeling",{**two(242,107),**one(172,66,182,102,248,174)}),
 ("q13","be gentle with yourself","feeling",{**two(83,146,190),**one(148,152,187,137)}),
 ("q14","end of summer saying goodbye to friends","moment",{**two(76),**one(158,155)}),
 ("q15",'"I miss you a little louder"',"exact",two(67)),
 ("q16","joy of being alive in small moments","feeling",{**two(86,80,84),**one(159,139,91,185,79,144)}),
 ("q17","leaving my childhood home","moment",{**two(48,41),**one(155,45,145,157)}),
 ("q18","doomed tragic love from greek myth","feeling",{**two(218,235,214),**one(169,208,219,221,223,225,217)}),
 ("q19","funny cartoon doodles","visual",{**two(*range(28,40)),**one(140)}),
 ("q20","calm aesthetic keyboard wallpaper","visual",two(93,94,95,96,97)),
 ("q21","starting over after making mistakes","moment",{**two(175,137),**one(151,163,149,210)}),
]
out = Path(__file__).parents[1]
yaml.safe_dump([{"id":q,"text":t,"kind":k,"expected":[R(i) for i,g in L.items() if g==2]} for q,t,k,L in Q],
               open(out/"queries.yaml","w"), sort_keys=False, allow_unicode=True)
with open(out/"labels.jsonl","w") as f:
    for q,_,_,L in Q:
        for i,g in L.items(): f.write(json.dumps({"query_id":q,"rel_path":R(i),"relevant":g})+"\n")
print(len(Q), "queries,", sum(len(L) for *_,L in Q), "labels")
