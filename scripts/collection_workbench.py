"""Loopback-only notebook for pasting public, source-linked reading notes.

No network client. No remote pages, scripts or arbitrary files are served.
The working notebook is private and temporary. Export reviewed records separately.
"""
from http.server import BaseHTTPRequestHandler, HTTPServer
from html import escape
from urllib.parse import urlsplit,parse_qs
from pathlib import Path
import gzip,hashlib,json,sqlite3
from contextlib import closing

ROOT=Path(__file__).resolve().parents[1]
PATH=ROOT/'website/.work/reading.sqlite'
ADDRESS=("127.0.0.1",3259)
HOST="%s:%s"%ADDRESS
ORIGIN='http://'+HOST
class Notes(BaseHTTPRequestHandler):
    def show(self,message=""):
        count,size=self.server.db.execute('select count(*),coalesce(sum(length(note)),0) from reading').fetchone()
        body=f"""<!doctype html><html lang=en><title>AusFigures | Local research notebook</title>
        <style>body{{margin:2em auto;max-width:58em;background:#171918;color:ivory;font:16px/1.6 monospace}}
        button,textarea{{font:inherit;padding:1em}}textarea{{display:block;width:90%;background:#222;color:#cff}}</style>
        <h1>Local research notebook</h1><p>Private staging · {count:,} citations · {size:,} bytes compressed</p>
        <p role=status>{escape(message)}</p>
        <form method=post><label>Public reading notes (JSON)<textarea name=notes rows=16 required></textarea></label>
        <button>Save citations</button></form><p>Each item requires a public URL, title and text. Repeated locators at
        the same URL update a single note. This notebook does not publish material.</p></html>""".encode()
        self.send_response(200)
        self.send_header("Content-Type","text/html; charset=utf-8")
        self.send_header('Content-Length',str(len(body)))
        self.send_header('Cache-Control','no-store')
        self.send_header('Content-Security-Policy',"default-src 'none'; form-action 'self'; frame-ancestors 'none'; style-src 'unsafe-inline'")
        self.end_headers()
        self.wfile.write(body)
    def do_GET(self):
        if self.headers.get('Host')!=HOST or self.path!='/':
            return self.send_error(404)
        self.show()
    def do_POST(self):
        if self.headers.get("Origin")!=ORIGIN or self.headers.get("Host")!=HOST or self.path!='/':
            return self.send_error(403)
        try:
            n=int(self.headers.get("Content-Length",0))
            if not 0<n<=1_500_000:
                return self.send_error(413)
            notes=json.loads(parse_qs(self.rfile.read(n).decode(),max_num_fields=1)['notes'][0])
            if not isinstance(notes,list) or not 1<=len(notes)<=500:
                raise ValueError("Expected an array of citations")
            with self.server.db as db:
                for row in notes:
                    url=row['url']
                    loc=row.get('locator','')
                    parsed=urlsplit(url)
                    if parsed.scheme not in ('http','https') or not parsed.hostname or parsed.username or len(url)>2000:
                        raise ValueError('Public source URL required')
                    if not row['title'] or not row['text'] or not isinstance(row['text'],str):
                        raise ValueError('Missing citation fields')
                    data=json.dumps(row,ensure_ascii=False).encode()
                    db.execute("insert or replace into reading values(?,?,?,?)",
                               (url,loc,hashlib.sha256(data).hexdigest(),gzip.compress(data,mtime=0)))
            self.show(f'Saved {len(notes)} citations')
        except (KeyError,IndexError,TypeError,ValueError,sqlite3.Error) as err:
            self.show('Could not import notes. '+str(err)[:90])
if __name__=='__main__':
    PATH.parent.mkdir(exist_ok=True,parents=True)
    with closing(sqlite3.connect(PATH)) as db, HTTPServer(ADDRESS, Notes) as server:
        db.execute("create table if not exists reading(url text,locator text,sha256 text,note blob,primary key(url,locator))")
        server.db=db
        print(ORIGIN,flush=True)
        server.serve_forever()
