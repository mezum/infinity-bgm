// Web 版の .wasm を node で動かす確かめ (ブラウザなしで回せる所): 1 曲を作曲 → 描画 → Dj で鳴らし、
// NaN が無い・無音でない、2 曲目へ繋がる、シークで位置が変わる。
// 流し方: cargo xtask web && node apps/web-player/check.mjs [target/web-player/infinity-bgm.wasm] [ジャンル]
import { readFileSync } from "node:fs";

const path = process.argv[2] ?? new URL("../../target/web-player/infinity-bgm.wasm", import.meta.url);
const genre = process.argv[3] ?? "j-core";
const { instance } = await WebAssembly.instantiate(readFileSync(path), {});
const w = instance.exports;
const ok = (c, m) => { if (!c) { console.error("NG:", m); process.exit(1); } };
const str = (p, n) => new TextDecoder().decode(new Uint8Array(w.memory.buffer, p, n));
const status = () => JSON.parse(str(w.status(), w.out_len()));
const run = (f) => { try { return f(); } catch (e) { console.error(str(w.panic_msg(), w.panic_len())); throw e; } };

ok(Object.keys(WebAssembly.Module.imports(new WebAssembly.Module(readFileSync(path)))).length === 0, "import が 0 個");
run(() => w.init(0, 1));
const groups = JSON.parse(str(w.genres(), w.out_len()));
ok(groups.flatMap((g) => g.genres).length >= 30, "全ジャンル");
const name = new TextEncoder().encode(genre);
new Uint8Array(w.memory.buffer, w.inbuf(name.length), name.length).set(name);
w.set_options(name.length, 99);

// 1 曲目を描き切る
let t = performance.now();
while (run(() => w.work(4096)) !== 2);
console.log(`1 曲目: ${status().song.title} (${((performance.now() - t) / 1000).toFixed(1)} s)`);
ok(w.wave_len() > 0, "波形");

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

// シーク
const before = status().song.pos;
run(() => w.seek(48000 * 60, 0));
mix(48000);
const after = status().song.pos;
ok(after > before + 48000 * 30, `シークで進む (${before} → ${after})`);

// スキップで 2 曲目へ
const id = status().song.id;
run(() => w.skip());
for (let i = 0; i < 120 && status().song.id === id; i++) mix(48000);
ok(status().song.id !== id, "スキップで 2 曲目へ");
console.log(`2 曲目: ${status().song.title}。OK (ピーク ${peak.toFixed(3)})`);
