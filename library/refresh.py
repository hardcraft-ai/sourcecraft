#!/usr/bin/env python3
"""Has a maker's datasheet changed since it was read?

    python3 library/refresh.py list [DAYS]          the sources by age: what was last seen more than DAYS days ago (90)
    python3 library/refresh.py check [DAYS] [MOST]  fetch those again, the oldest first, at most MOST documents (100)

The same document, or another file with the same revision printed on it, is marked as seen today. Another revision is told
and nothing is changed: that part has to be read again. One request a second, one host at a time; a host that refuses
three times is left alone. A maker often stamps a new date on the same revision, and with it the part's status: such a
file is told too. PARTS_DB as in load.py.
"""
import collections
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import time

import load

QUERY = """select coalesce(json_agg(json_build_object('part', part, 'url', url, 'revision', revision, 'sha256', sha256, 'seen', seen) order by seen nulls first, part), '[]')
from (select *, coalesce(checked, fetched) as seen from source) s where seen is null or seen < current_date - {days};"""


def fetch(url, path):
    """The document into `path`; returns why not, or None."""
    r = subprocess.run(["curl", "-sSL", "--proto", "=https", "--max-time", "60", "--max-filesize", "60000000", "-A", "Mozilla/5.0 (compatible; datasheet-reader)", "-w", "%{http_code}", "-o", path, url],
                       capture_output=True, text=True, check=False)
    if not os.path.exists(path):
        return f"http {r.stdout[-3:]}"
    with open(path, "rb") as f:
        return None if f.read(5) == b"%PDF-" else f"http {r.stdout[-3:]}, not a PDF"


def same_revision(path, revision):
    """Is the revision's number (its first word with a digit in it) printed in the document?"""
    text = subprocess.run(["pdftotext", path, "-"], capture_output=True, text=True, errors="replace", check=False).stdout
    key = next((w for w in re.findall(r"[\w./-]+", revision) if re.search(r"\d", w) and len(w) >= 5), None)
    return bool(key) and re.search(rf"(?<!\w){re.escape(key)}(?!\w)", text) is not None


def main():
    what, days = sys.argv[1] if len(sys.argv) > 1 else "", int(sys.argv[2]) if len(sys.argv) > 2 else 90
    if what not in ("list", "check"):
        sys.exit(__doc__)
    docs = collections.OrderedDict()
    for s in json.loads(load.psql(QUERY.format(days=days))):
        docs.setdefault(s["url"], []).append(s)
    if what == "list":
        for url, ss in docs.items():
            print(f"{ss[0]['seen'] or 'never':10}  {', '.join(s['part'] for s in ss)}  {url}")
        print(f"{len(docs)} documents not seen for {days} days")
        return
    today, no, tally, sql = datetime.date.today().isoformat(), collections.Counter(), collections.Counter(), []
    for url, ss in list(docs.items())[:int(sys.argv[3]) if len(sys.argv) > 3 else 100]:
        host, names = url.split("/")[2], ", ".join(s["part"] for s in ss)
        if no[host] >= 3:
            tally["left alone, the host refuses"] += 1
            continue
        with tempfile.TemporaryDirectory() as d:
            why = fetch(url, f"{d}/d.pdf")
            time.sleep(1)
            if why:
                no[host] += 1
                tally["not fetched"] += 1
                print(f"{names}: {why}  {url}")
                continue
            with open(f"{d}/d.pdf", "rb") as f:
                sha = hashlib.sha256(f.read()).hexdigest()
            for s in ss:
                if sha == s["sha256"]:
                    how = "the same"
                elif same_revision(f"{d}/d.pdf", s["revision"]):
                    how = "the same revision in a new file"
                    print(f"{s['part']}: {how}, look at its status  {url}")
                else:
                    tally["CHANGED"] += 1
                    print(f"{s['part']}: CHANGED, was {s['revision']}; read it again  {url}")
                    continue
                tally[how] += 1
                sql.append(f"update source set checked = {load.q(today)}, sha256 = {load.q(sha)} where part = {load.q(s['part'])};")
    if sql:
        load.psql("\n".join(sql))
    print(", ".join(f"{n} {k}" for k, n in tally.items()) or "nothing to check")


if __name__ == "__main__":
    main()
