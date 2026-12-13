"""Stream full, public Australian issue texts for previously unindexed items.

Input: a local GLAM Workbench periodical text export or a retained subset.
No network or automatic publication. Offsets refer to the source UTF-8 text,
not the public record. The small reading file is disposable.
"""
import csv
import gzip
import hashlib
import json
import re
import sys
import zipfile
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "website/.work"
STORE = ROOT / "data/interim/research_query_matrix/duckdb-harvest"
MATRIX = ROOT / "docs/rust-migration/query-matrix.csv"
BATCH = ROOT / "data/interim/collection-expansion/2026-12-12"
# Follow variants from the archive labels, independent of OCR word order.
NAMES = {
    "apparition": r"apparitions?|wraiths?|ghostly (?:form|figure|[a-z]+ man|girl|woman)|revenants?",
    "spectre": r"spectres?|specters?|spectral (?:figures?|[a-z]+man|lad[yi]|forms?|face|hand|horseman|rider)",
    "phantom": r"phantom (?:\w+ )?(?:man|woman|girl|boy|lad[yis]+|monk|ghost|figure|horseman|rider|miner|trooper|sailor|driver|soldier|shepherd|bride|nun|bushranger|child|aboriginal|maiden|wanderer|visitor|couple|player|dancer|pirate|hitchhiker)",
    "wild": r"wild (?:man|men|woman) of|wood devil|(?:australian|queensland|victorian|nsw) (?:giant|gorilla|ape)",
    "hairy": r"hairy ?(?:man|men|giant)|hairy (?:human|creature|monster|woman|ape|biped)",
    "yowie": r"yowie[s]?|yowrie|yahoo devil",
    "creek": r"fisher.?s ghost|ghost of (?:fred\w* )?fisher",
    "theatre": r"federici|mephistopheles",
    "white-lady": r"(?:lady|girl|woman|man|figure) in white|white (?:lady|woman|figure|nun)",
    "black-lady": r"(?:lady|woman|figure) in black|black lady",
    "ghost-site": r"ghosts?|spooks?|poltergeists?|headless (?:man|men|woman|rider|horseman)|banshees?",
    "haunting": r"haunt(?:s|ed|ing) (?:by |the |a )?(?:him|her|figure|man|woman|girl|boy|child|hotel|house|castle|home|place|road|theatre|street|hut|mansion|inn|cottage|pub|room|bridge|station|building|cell|corridor|gaol|farm|ghost|ship|prison|site|mine|town)",
    "fairy": r"fairies|fairy (?:queen|godmother|maiden|prince\w*|girl|folk|king|princess|people|land|tale|boy)|(?:tooth|water|good|wicked|little|bush|beautiful) fairy|pixies?|goblins?|leprechauns?|elves|mermaids?|selkies?|nymphs?|ogres?",
    "witch": r"witch(?:es)?|witchcraft|warlocks?|sorcer(?:ers?|ess(?:es)?)|wizards?|vampires?|zombies?|werewolves|werewolf|genie|genii|gorgons?|frankenstein|dracula|devil (?:himself|appeared|said|came|took|wore)",
    "unlabelled-form": r"supernatural (?:being|figure|visitor|person|presence)|(?:shadowy|strange|mysterious|white|pale|luminous|ghostly|shrouded|glowing) (?:human )?(?:figures?|forms?)|(?:(?:spirit|shade|soul|vision) of (?:the |my |her |his )?(?:late|deceased|departed|dead|husband|wife|mother|father|daughte\w*|child|sister|son|brother|friend|girl|woman|man|groom|murdered|lost))",
}
NOISE = re.compile(r"\b(?:ghosts? of (?:a |the )?(?:chance|smile|show|hope|doubt|idea|excuse|suspicion|sign|shadow|sound|grin|resemblance|difference|notion)|ghost (?:towns?|gum[s]?|writers?|crabs?|ship[s]?|bats?|sharks?|stories|story|walks|train[s]?|draft|moth[s]?)|(?:wizard|witch) of (?:the )?(?:turf|wicket|willow|ball|bat|bowling|piano|odds)|vampire (?:jet|bat|fighter)|yowie bay|spook (?:plane|story)|witch (?:hazel|doctor|hunt)|fairy penguin)",re.I)
SENSITIVE = re.compile(r"\b(?:aborigin\w*|indigenous|totem\w*|tribal|restricted|initiat(?:ion|ed)|corrobor\w*|dreamtime|sacred|sorcer(?:y|er) of the tribe|blackfell\w*|first nations|torres strait|ceremoni\w*|koori\w*)\b", re.I)
HUMAN = re.compile(r"\b(?:ghosts?|spirits?|wom[ae]n|m[ae]n|boys?|girls?|lady|ladies|prince|princess|human|bride|murdered|death|deceased|died|dead|wife|husband|son|daughter|children|child|sisters?|brothers?|father|mother|faces?|figures?|heads?|soldier|hand|hands|dressed|dresses|he|she|her|his|riders?|actor|actress)\b",re.I)
SIGNAL = re.compile(r"\b(?:appeared|apparitions?|deceased|materialis\w*|seen|saw|murder\w*|said|visits?|walk\w*|vanish\w*|dead|told|grave\w*|haunt\w*|encounter\w*|legend\w*|tradition\w*|died|death|sightings?|appears?|returned|alleged|supposed|graveyard|cemetery|disappear\w*|danced|met|described|named|called|we[ea]r\w*|dress\w*|terrified|frighten\w*|evidence|belief|believed|watched|dream\w*)\b",re.I)
AU = re.compile(r"\b(?:Australia\w*|Victoria|Queensland\w*|Sydney|Melbourne|Geelong|Adelaide|Perth|Brisbane|Darwin|Hobart|Canberra|Cairns|Ballarat|Bathurst|Townsville|Bendigo|New South Wales|Launceston|Tasmania|Gippsland|NSW|Wagga|Kalgoorlie|Fremantle|Campbelltown|Wollongong|Broken Hill|Hunter Valley|Blue Mountains|Gold Coast|Murray|Anzac|Warrnambool|Australian bush|outback|squatter\w*|bushranger\w*|swagman|digger|billabong|Qld|N\.S\.W|VIC\.|Q'land|Aussie)\b",re.I)
ABROAD = re.compile(r"\b(?:London|America\w*|Britain|Kentucky|New York|Boston|New Zealand|England|Paris|Ireland|Japan|Scotland|France|China|Hollywood|Wellington|Germany|Africa|India|Italy|Canada|Wales|Russia)\b",re.I)
NAME = re.compile(r"((?:18|19|20)\d\d-\d\d-\d\d)-(nla\.obj-\d+)\.txt$")
SPACE = re.compile(r"\s+")
def norm(x):
    return SPACE.sub(" ",re.sub(r"(?<=\w)-\s*\n(?=[a-z])","",x)).strip()

def terms():
    # Narrow discovery combinations are relaxed to one anchor + local support.
    with MATRIX.open() as f:
        keys={row["query_id"] for row in csv.DictReader(f)}
    assert not NAMES.keys()-keys
    return re.compile(r"\b(?:"+"|".join(f"(?P<g{i}>{v})" for i,v in enumerate(NAMES.values()))+r")\b",re.ASCII)

def hits(text,pat):
    low=text.lower()
    if len(low)!=len(text):low=text.translate(str.maketrans("ABCDEFGHIJKLMNOPQRSTUVWXYZ","abcdefghijklmnopqrstuvwxyz"))
    last=-1
    for m in pat.finditer(low):
        if m.start()<last or NOISE.match(low,m.start()):continue
        near=norm(text[max(0,m.start()-209):m.end()+237])
        if SENSITIVE.search(near):continue
        key=list(NAMES)[int(m.lastgroup[1:])]
        supported=SIGNAL.search(near)
        human=HUMAN.search(near)
        anchor=bool(AU.search(near))
        specific=key in {"apparition","spectre","theatre","creek","hairy","yowie","wild","phantom"}
        strong=bool(re.search(r"ghost(?:s)? of (?:a |the |an |her |his |my |your )?(?:old |late |dead |little |young )?(?:[A-Z][a-z]*|fellow|woman|man|girl|child|soldier|boy|father|mother|murdered|wife|husband|friend|son|daughter|lover|miner|first|old|rider)|(?:lady|girl|woman|man|soldier|boy).{0,23}ghost|ghost.{0,35}(?:haunt|apparition|appear|seen)|(?:haunt|apparition).{0,38}ghost",near))
        if not (specific or supported or strong or (human and anchor)):continue
        if key in {"white-lady","black-lady","haunting"} and not re.search(r"ghost|spirit|legend|disappear|vanish|haunt|fear|dead|murder|apparition|eerie|strange|supernatural|phantom|tale|fright",near,re.I):continue
        score=(anchor*6+bool(supported)*2+bool(human)+specific*2+strong*5-bool(ABROAD.search(near))*3)
        # Combine close matches as one discovery excerpt. Only a human can decide the unit.
        last=m.end()+184
        yield [m.start(),m.end(),key,score,near]

def paths(args):
    if args:
        for a in args:yield Path(a)
    else:
        for x in sorted((STORE/"input").glob("*.zip")):yield x

def scan(files,name):
    WORK.mkdir(exist_ok=True)
    out=WORK/(name+".jsonl.gz")
    pat=terms()
    stats=Counter();seen=set();books=Counter()
    with gzip.open(out,"wt",compresslevel=3) as f:
        for path in files:
            if not zipfile.is_zipfile(path):continue
            with zipfile.ZipFile(path) as z:
                for entry in z.infolist():
                    match=NAME.search(entry.filename)
                    if not match or match[2] in seen or entry.file_size>8_000_000:continue
                    date,oid=match.groups()
                    if not "1825"<=date[:4]<="2026":continue
                    seen.add(oid)
                    books[entry.filename.split("/")[0]]+=1
                    b=z.read(entry)
                    text=b.decode("utf8",errors="replace")
                    stats["issues"]+=1
                    for start,end,key,score,near in hits(text,pat):
                        stats["windows"]+=1
                        row=[stats["windows"],oid,date,key,score,start,end,path.name,entry.filename,near]
                        print(json.dumps(row,ensure_ascii=False),file=f)
                    if stats["issues"]%400==0:print(dict(stats),flush=True)
    print(dict(stats),out,out.stat().st_size,flush=True)
    (BATCH/(name+".summary.json")).write_text(json.dumps({"scan":stats,"sources":books},indent=2)+"\n")
if __name__=="__main__":
    scan(paths(sys.argv[2:]),sys.argv[1] if len(sys.argv)>1 else "periodicals")
