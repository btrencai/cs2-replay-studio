"""Build the redistributable numeric model / sticker index. No images embedded.
Pass a folder containing local CS2 scripts/items/items_game.txt and
csgo_schinese.txt / csgo_english.txt (all three in the same folder).
Source 2 handles: https://github.com/skadistats/clarity/blob/master/src/main/java/skadistats/clarity/util/MurmurHash.java
"""
import sys,json,re
from pathlib import Path

def source_id(text, resource=False):
    # Valve StringToken and 64B resource lookup for public item names.
    b=text.lower().encode("ascii")
    m=0x5bd1e995
    def mul(x): return (x*m)&0xffffffff
    a=(0xedabcdef if resource else 0x31415926)^len(b)
    c=0
    for i in range(0,len(b)//4*4,4):
        x=mul(int.from_bytes(b[i:i+4],'little'))
        v=mul(x^(x>>24))
        if resource and i%8: c=mul(c)^v
        else: a=mul(a)^v
    if len(b)%4:
        tail=int.from_bytes(b[len(b)//4*4:],'little')
        if resource:c=mul(c^tail)
        else:a=mul(a^tail)
    if not resource:
        a=mul(a^(a>>13))
        return a^(a>>15)
    a=mul(a^(c>>18))
    c=mul(c^(a>>22))
    a=mul(a^(c>>17))
    c=mul(c^(a>>19))
    return (a<<32)|c

def entries(text,group):
    for section in re.findall(r'\n\t"'+group+r'"\s*\{(.*?)\n\t\}',text,re.S):
        for k,b in re.findall(r'\n\t\t"(\d+)"\s*\{(.*?)\n\t\t\}',section,re.S):
            yield int(k),dict(re.findall(r'"([^"\r\n]+)"\s+"([^"\r\n]*)"',b))

def build(source):
    def language(lang):
        txt=(source/('csgo_'+lang+'.txt')).read_text("utf8")
        return {k.lower():v for k,v in re.findall(r'^\s*"([^"\r\n]+)"[ \t]+"((?:\\.|[^"\\\r\n])*)"',txt,re.M)}
    text=(source/'items_game.txt').read_text('utf8')
    cn,en=language('schinese'),language('english')
    knives={}
    for k,d in entries(text,'items'):
        if (500<=k<530 or k in (42,59)) and 'model_world' in d:
            knives[k]=[source_id(d['name']),source_id(d['model_world'],True)]
    assert len(knives)>=22 and knives[515]==[4104966097,13478092056631755737]
    assert knives[507]==[4264343173,1494623824775979189]
    tags={}
    for k,d in entries(text,'sticker_kits'):
        mat=d.get("sticker_material","").lower()
        tag=d.get('item_name','').lstrip('#').lower()
        if not mat or 'graffiti' in mat or tag.startswith('spraykit') or 'patch' in mat.split('/')[0] or mat.split('/')[-1].startswith("patch_"):continue
        zh=cn.get(tag) or en.get(tag)
        if not zh:continue
        tags[k]=[k,zh,en.get(tag,''),mat]
    dest=Path(__file__).resolve().parents[1]/'assets'
    dest.mkdir(exist_ok=True)
    (dest/'models.json').write_text(json.dumps(knives,indent=2)+'\n',encoding="utf8")
    (dest/'stickers.json').write_text('[\n'+',\n'.join(json.dumps(x,ensure_ascii=False) for x in tags.values())+'\n]\n',encoding="utf8")
    print(len(knives),len(tags))
if __name__=='__main__':build(Path(sys.argv[1]))
