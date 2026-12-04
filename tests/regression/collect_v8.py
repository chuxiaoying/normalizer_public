import gzip,json,sys,time
from pathlib import Path
from urllib.parse import unquote,urlsplit
base=Path(sys.argv[1]).resolve()
prefix=str(base/'implementation/tools')+'/'
out=Path(sys.argv[2]); raw=out/'v8'
stats=out/'v8-processes.tsv'
with gzip.open(out/'v8-own.ndjson.gz','at',compresslevel=3,encoding='utf8') as dest, stats.open('a',buffering=1) as index:
    while True:
        done=(out/'e2e.exit').exists()
        age=time.time()-0.7
        for p in sorted(raw.glob('coverage-*.json')):
            try:
                if not done and p.stat().st_mtime>age: continue
                data=json.loads(p.read_text())
                own=[]
                for node in data['result']:
                    url=node.get('url','')
                    if not url.startswith('file:'): continue
                    file=unquote(urlsplit(url).path)
                    if not file.startswith(prefix) or '/node_modules/' in file: continue
                    own.append(dict(file=file.removeprefix(str(base)+'/'),functions=node['functions']))
                if own:
                    dest.write(json.dumps(dict(process=p.name,files=own),separators=(',',':'))+'\n')
                index.write(f'{p.name}\t{len(own)}\n')
                p.unlink()
            except (FileNotFoundError, json.JSONDecodeError):
                if done: raise
        dest.flush()
        if done: break
        time.sleep(1)
(out/'v8.done').touch()
