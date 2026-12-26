// Web 版の .wasm を node で動かす確かめ (ブラウザなしで回せる所): 1 曲を作曲 → 描画 → Dj で鳴らし、
// NaN が無い・無音でない、2 曲目へ繋がる、シークで位置が変わる、ジャンルとシードを指定すると同じ曲を作り直せる (restore)、
// 次の曲の作り直し (regenerate。つなぎの最中は効かない)、つなぎ方の固定 (set_transition)、ジャンルの説明 (blurb)。
// 流し方: cargo xtask web && node apps/web-player/check.mjs [target/web-player/infinity-bgm.wasm] [ジャンル]
import { readFileSync } from "node:fs";
import vm from "node:vm";

const path = process.argv[2] ?? new URL("../../target/web-player/infinity-bgm.wasm", import.meta.url);
const genre = process.argv[3] ?? "j-core";
const { instance } = await WebAssembly.instantiate(readFileSync(path), {});
const w = instance.exports;
const ok = (c, m) => { if (!c) { console.error("NG:", m); process.exit(1); } };
const str = (p, n) => new TextDecoder().decode(new Uint8Array(w.memory.buffer, p, n));
const status = () => JSON.parse(str(w.status(0), w.out_len()));
const run = (f) => f(); // パニックは理由を残さず止まる (immediate-abort)

// テーマの色: style.css のカスタムプロパティ (light-dark(ライト, ダーク)) が docs/gui.md の「テーマ」の表 (= apps/player/src/theme.rs) と同じ。
// 表の名前 `ui.text_muted`・`cue[0]` は --text-muted・--cue-0。Web 版に無い部品の色 (飛ぶ先の線・ミュート中のボタン) だけは無くてよい
{
  const css = readFileSync(new URL("web/style.css", import.meta.url), "utf8");
  const vars = new Map([...css.matchAll(/--([\w-]+):\s*light-dark\((#[0-9a-f]+),\s*(#[0-9a-f]+)\)/g)].map((m) => [m[1], [m[3], m[2]]]));
  const md = readFileSync(new URL("../../docs/gui.md", import.meta.url), "utf8");
  const table = md.slice(md.indexOf("## テーマ"), md.indexOf("## 自動更新"));
  const seen = new Set();
  for (const row of table.split("\n").filter((l) => l.startsWith("| `"))) {
    const [name, dark, light] = row.split("|").slice(1, 4).map((c) => [...c.matchAll(/`([^`]+)`/g)].map((m) => m[1]));
    name.forEach((n, i) => {
      const v = n.replace(/^ui\./, "").replace(/\[(\d)\]/, "-$1").replaceAll("_", "-");
      if (["seek-hover", "danger"].includes(v)) return;
      ok(vars.has(v), `style.css に --${v}`);
      ok(vars.get(v)[0] === dark[i] && vars.get(v)[1] === light[i], `--${v}: ${vars.get(v)} / 表 ${dark[i]} ${light[i]}`);
      seen.add(v);
    });
  }
  for (const v of vars.keys()) ok(seen.has(v), `--${v} が表にある`);
}

// worker.js: wasm を読み終わる前の操作は捨てずに、init のあとで順に効く (wasm は呼び出しを記録するだけの偽物)
{
  const calls = [], out = [];
  const memory = { buffer: new TextEncoder().encode("{}").buffer }; // 文字列はどれも 0 番地の "{}"
  const exports = new Proxy({}, { get: (_, k) => k === "memory" ? memory : (...a) => { calls.push([k, ...a]); return k === "out_len" ? 2 : 0; } });
  let loaded;
  const c = vm.createContext({
    TextDecoder, TextEncoder, performance, setTimeout, clearTimeout,
    MessageChannel: class { port1 = {}; port2 = { postMessage() {} }; },
    WebAssembly: { instantiate: async () => ({ instance: { exports } }), RuntimeError: WebAssembly.RuntimeError },
    fetch: () => new Promise((r) => { loaded = () => r({ ok: true, arrayBuffer: async () => null }); }),
    postMessage: (m) => out.push(m),
  });
  vm.runInContext(readFileSync(new URL("web/worker.js", import.meta.url), "utf8"), c);
  const send = (data) => c.onmessage({ data });
  const init = send({ type: "init", wasm: "", seed: [0, 1], genres: [], mood: 99, transition: "" });
  send({ type: "options", genres: [], mood: 2 });
  send({ type: "regen" });
  ok(calls.length === 0, "wasm を読む前は呼ばない");
  loaded();
  await init;
  const at = (k) => calls.filter((x) => x[0] === k);
  ok(at("set_options").map((x) => x[2]).join() === "99,2", "読む前に変えた明るさが init のあとで効く");
  ok(at("regenerate").length === 1, "読む前の作り直しも 1 回効く");
  ok(!out.some((m) => m.type === "error"), `worker.js のエラー: ${JSON.stringify(out)}`);
}

ok(Object.keys(WebAssembly.Module.imports(new WebAssembly.Module(readFileSync(path)))).length === 0, "import が 0 個");
run(() => w.init(0, 1));
const groups = JSON.parse(str(w.genres(), w.out_len()));
ok(groups.flatMap((g) => g.genres).length >= 30, "全ジャンル");
ok(groups.flatMap((g) => g.genres).every((x) => x.blurb), "どのジャンルにも説明がある");
const kinds = JSON.parse(str(w.transitions(), w.out_len()));
ok(kinds.length >= 7 && kinds.every((k) => k.name && k.label), "つなぎ方の選択肢");
const put = (s) => { const b = new TextEncoder().encode(s); const p = w.inbuf(b.length); new Uint8Array(w.memory.buffer, p, b.length).set(b); return b.length; };
const name = new TextEncoder().encode(genre);
new Uint8Array(w.memory.buffer, w.inbuf(name.length), name.length).set(name);
w.set_options(name.length, 99);

// 1 曲目を描き切る
let t = performance.now();
while (run(() => w.work(4096)) !== 2);
const song1 = status().a;
ok(song1.id && Number.isInteger(song1.seed), "再生中の曲のジャンルとシード");
console.log(`1 曲目: ${song1.title} (${((performance.now() - t) / 1000).toFixed(1)} s)`);

// 10 秒鳴らす
const CH = 1024;
let peak = 0;
const mix = (frames) => {
  for (let i = 0; i < frames / CH; i++) {
    const p = run(() => w.mix(CH));
    for (const x of new Float32Array(w.memory.buffer, p, CH * 2)) {
      ok(Number.isFinite(x), "NaN が無い");
      peak = Math.max(peak, Math.abs(x));
    }
    while ([1, 3].includes(run(() => w.work(4096)))); // 次の曲もここで描く (区切りの合間に)
  }
};
mix(48000 * 10);
ok(peak > 0.01, `無音でない (ピーク ${peak})`);
ok(status().decks[0], "デッキ A"); // 波形・目盛りは直前の status のデッキから引く
const marks = JSON.parse(str(w.wave_marks(0), w.out_len()));
ok(w.wave_len(0) > 0 && marks.bars.length > 8, "波形と目盛り");

// シーク
const before = status().decks[0].frame;
run(() => w.seek(48000 * 60, 0));
mix(48000);
const after = status().decks[0].frame;
ok(after > before + 48000 * 30, `シークで進む (${before} → ${after})`);

// 作り直す: 次の曲 (描きかけ・描き終えた) を捨てて別の曲を作る
while (!status().b) run(() => w.work(4096));
const b0 = status().b.title;
ok(status().regen, "作り直せる");
run(() => w.regenerate());
ok(status().b === null, "次の曲を捨てる");
while (run(() => w.work(1 << 20)) !== 2);
ok(status().b && status().b.title !== b0, `別の曲になる (${b0} → ${status().b.title})`);

// つなぎ方を固定 (エコーアウト) してスキップ → 予定がその種類。つなぎの最中は作り直せない
const echo = kinds.find((k) => k.name === "echo_out");
ok(echo, "エコーアウト");
run(() => w.set_transition(put(echo.name)));
const id = status().a.title;
run(() => w.skip());
mix(CH);
ok(status().foot.text.includes(echo.label), `固定したつなぎ方 (${status().foot.text})`);
for (let i = 0; i < 60 && !status().foot.text.includes("進行中"); i++) mix(CH * 12);
ok(!status().regen, "つなぎの最中は作り直せない");
const b1 = status().b?.title;
run(() => w.regenerate());
ok(status().b?.title === b1, "つなぎの最中の作り直しは効かない");
run(() => w.set_transition(put("")));
for (let i = 0; i < 120 && status().a.title === id; i++) mix(48000);
ok(status().a.title !== id, "スキップで 2 曲目へ");
ok(status().done >= 1, "つなぎの数");
console.log(`2 曲目: ${status().a.title}`);

// restore: 別のシードで始め直しても、1 曲目のジャンルとシードを指定すれば同じ曲になる (2 回とも)
for (const s of [7, 8]) {
  run(() => w.init(0, s));
  const g = new TextEncoder().encode(song1.id);
  new Uint8Array(w.memory.buffer, w.inbuf(g.length), g.length).set(g);
  w.set_options(0, 99);
  new Uint8Array(w.memory.buffer, w.inbuf(g.length), g.length).set(g);
  w.restore(g.length, Math.floor(song1.seed / 2 ** 32), song1.seed >>> 0);
  while (run(() => w.work(1 << 20)) !== 2);
  const a = status().a;
  ok(a.title === song1.title && a.seed === song1.seed, `同じシードで同じ曲 (${a.title} / ${song1.title})`);
}
console.log(`作り直し: ${song1.title}。OK (ピーク ${peak.toFixed(3)})`);
