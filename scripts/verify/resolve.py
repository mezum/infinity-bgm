# 使い方: python3 resolve.py <README に足す項目> <BUILTIN の長さ>  (検証用ワークツリーで。衝突を「両方残す」で解く)
import re, sys
item, n = sys.argv[1], sys.argv[2]
def both(path, sep=""):
    s = open(path, encoding="utf-8").read()
    s = re.sub(r"<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n", lambda m: m.group(1) + sep + m.group(2), s, flags=re.S)
    open(path, "w", encoding="utf-8").write(s)
    return s
g = "crates/compose-std/src/compose/genre.rs"
s = re.sub(r"(const BUILTIN: \[GenreDef; \d+\] = \[\n)+", f"const BUILTIN: [GenreDef; {n}] = [\n", both(g)); open(g, "w", encoding="utf-8").write(s)
both("crates/compose/src/compose/tests/genre/mod.rs")
both("crates/compose/src/compose/tests/render/mod.rs")
both("src/ui.rs", "        }\n")
p = "README.md"; s = open(p, encoding="utf-8").read()
s = re.sub(r"<<<<<<< [^\n]*\n(.*?)=======\n.*?>>>>>>> [^\n]*\n", lambda m: m.group(1).replace("。省略時はシードから選ぶ", " / " + item + "。省略時はシードから選ぶ"), s, flags=re.S)
open(p, "w", encoding="utf-8").write(s)
