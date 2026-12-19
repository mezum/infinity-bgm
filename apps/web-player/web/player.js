// 画面 (メインスレッド): worker.js (作曲・描画・ミキサー) と AudioWorklet (worklet.js)、波形の Worker (wave.js) をつなぐ。
// 並びと文言はデスクトップ版 (apps/player の GUI) に合わせる。ここでは重い処理をしない。
// 保存するのは音量とジャンルの選択だけ (localStorage)。パスはすべてこのファイルからの相対
const V = "__VERSION__";
const url = (f) => new URL(`./${f}?v=${V}`, import.meta.url).href;
const $ = (id) => document.getElementById(id);
const KEY = "infinity-bgm/web-player";
let saved = {};
try { saved = JSON.parse(localStorage.getItem(KEY)) || {}; } catch {}
const save = () => { try { localStorage.setItem(KEY, JSON.stringify({ volume: saved.volume, genres: saved.genres })); } catch {} };
// 開発用サーバ (cargo web) の再読み込みが使う口。サイトに置いたページでは誰も触らない (ふだんは音量とジャンルの選択だけが戻る):
// restore = 開き直したときの続き (ここで 1 回だけ読む)、state() = 続きに要るもの、isPlaying()、onBoundary = 曲の切れ目で呼ぶ
const hook = (globalThis.infinityBgm ??= {});
const restore = hook.restore;
delete hook.restore;
if (restore) Object.assign(saved, { volume: restore.volume, genres: restore.genres });

let groups = [];
let enabled = new Set(saved.genres || []); // 空 = 全ジャンル (デスクトップ版と同じ)
let ctx = null, node = null, playing = false, st = null;
let waveWorker = null;
const canWave = "transferControlToOffscreen" in HTMLCanvasElement.prototype;

const worker = new Worker(url("worker.js"));
const seed = crypto.getRandomValues(new Uint32Array(2));
const mood = () => ($("moodAuto").checked ? 99 : Number($("mood").value));
if (restore) {
  $("moodAuto").checked = restore.mood === 99;
  if (restore.mood !== 99) $("mood").value = restore.mood;
}
// 再読み込みの前の曲を、同じジャンル・シード・明るさで作り直して最初に鳴らす
const first = restore?.seed != null ? { genre: restore.genre, seed: restore.seed } : undefined;
worker.postMessage({ type: "init", wasm: url("infinity-bgm.wasm"), seed: [seed[0], seed[1]], genres: [...enabled], mood: mood(), restore: first });
const sendOptions = () => worker.postMessage({ type: "options", genres: [...enabled], mood: mood() });

// 波形の並び (wave.js と同じ): デッキごとに拡大波形と全体波形 (高さ 14 px)。デッキの中の間 4 px、デッキどうし 8 px
function geom(w, h) {
  const zh = Math.max(16, (h - 8 - 2 * (4 + 14)) / 2);
  return [0, 1].map((i) => {
    const y = i * (zh + 4 + 14 + 8);
    return { zy: y, zh, oy: y + zh + 4, oh: 14 };
  });
}

// ---- 再生 ----
const PLAY = "M8 5v14l11-7z", PAUSE = "M6 5h4v14H6zm8 0h4v14h-4z";
$("volume").value = saved.volume ?? 80;
const vol = () => (Number($("volume").value) / 100) ** 2; // 小さい音量を細かく
const volText = () => { $("volText").textContent = `${$("volume").value}%`; };
volText();
$("volume").oninput = () => {
  saved.volume = Number($("volume").value);
  save();
  volText();
  node?.port.postMessage({ vol: vol() });
};

// AudioContext はクリックの中で作る (自動再生の制限)。描画は 48 kHz 固定
async function togglePlay() {
  if (!ctx) {
    ctx = new AudioContext({ sampleRate: 48000, latencyHint: "playback" });
    ctx.resume();
    try {
      await ctx.audioWorklet.addModule(url("worklet.js"));
    } catch (e) {
      $("error").textContent = `エラー: AudioWorklet を使えません: ${e}`;
      return;
    }
    node = new AudioWorkletNode(ctx, "infinity-bgm-out", { outputChannelCount: [2] });
    node.connect(ctx.destination);
    const ch = new MessageChannel(); // worker → AudioWorklet を直接
    node.port.postMessage({ audio: ch.port2, vol: vol() }, [ch.port2]);
    worker.postMessage({ type: "audio", port: ch.port1 }, [ch.port1]);
  }
  playing = !playing;
  if (playing) ctx.resume();
  node.port.postMessage({ playing });
  worker.postMessage({ type: "playing", v: playing });
  $("playIcon").firstElementChild.setAttribute("d", playing ? PAUSE : PLAY);
}
$("play").onclick = togglePlay;
hook.isPlaying = () => playing;
hook.state = () => ({ genre: st?.a?.id, seed: st?.a?.seed, mood: mood(), playing, volume: Number($("volume").value), genres: [...enabled] });
if (restore?.playing) {
  // 再読み込みの前に鳴っていた: 続けて鳴らす。ブラウザが操作なしの再生を止めたら止まった状態に戻す (再生ボタン 1 回で続く)
  togglePlay().then(() => setTimeout(() => { if (playing && ctx?.state !== "running") togglePlay(); }, 500));
}
$("skip").onclick = () => worker.postMessage({ type: "skip" });

// ---- 明るさ (スライダー + おまかせ。おまかせの間はスライダーを薄く、動かすとおまかせが外れる) ----
function moodShow() {
  const auto = $("moodAuto").checked;
  const v = Number($("mood").value);
  $("mood").classList.toggle("auto", auto);
  $("moodText").textContent = auto ? "おまかせ" : v === 0 ? "0" : (v > 0 ? "+" : "") + v;
}
$("mood").oninput = () => { $("moodAuto").checked = false; moodShow(); sendOptions(); };
$("moodAuto").onchange = () => { moodShow(); sendOptions(); };
moodShow();

// ---- 波形: OffscreenCanvas を波形の Worker に渡して描く。見出しで畳むと Worker ごと止める ----
function setWave(on) {
  waveWorker?.terminate();
  waveWorker = null;
  $("panel").querySelector("canvas")?.remove();
  $("panel").classList.toggle("nocanvas", on && !canWave);
  if (!on || !canWave) return;
  const cv = document.createElement("canvas");
  $("panel").prepend(cv);
  const off = cv.transferControlToOffscreen();
  waveWorker = new Worker(url("wave.js"));
  const ch = new MessageChannel(); // worker.js → wave.js を直接
  waveWorker.postMessage({ canvas: off, port: ch.port2 }, [off, ch.port2]);
  worker.postMessage({ type: "wave", port: ch.port1 }, [ch.port1]);
  layout();
}
function layout() {
  const r = $("panel").getBoundingClientRect();
  const g = geom(r.width, r.height)[0];
  Object.assign($("seekbar").style, { left: "0", width: "100%", top: `${g.oy}px`, height: `${g.oh}px` });
  Object.assign($("refused").style, { left: `${Math.round(r.width / 2 + 12)}px`, top: `${Math.round(g.zh / 2 - 6)}px` });
  waveWorker?.postMessage({ size: { w: r.width, h: r.height, dpr: devicePixelRatio || 1 } });
}
new ResizeObserver(layout).observe($("panel"));
$("fold").onclick = () => {
  const open = !$("viz").classList.toggle("closed");
  $("fold").setAttribute("aria-expanded", open);
  setWave(open);
};
setWave(true);

// A の全体波形をクリックすると、その位置へ飛ぶ (描き終えた再生中の曲の中。次の繋ぎの少し手前まで)
let refusedTimer = 0;
$("seekbar").onpointerdown = (e) => {
  const a = st?.a;
  if (!a) return;
  if (a.limit < 0) {
    $("refused").classList.add("on");
    clearTimeout(refusedTimer);
    refusedTimer = setTimeout(() => $("refused").classList.remove("on"), 1500);
    return;
  }
  const r = $("seekbar").getBoundingClientRect();
  const f = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * a.total;
  worker.postMessage({ type: "seek", frame: Math.min(f, a.limit) });
};

// ---- 「?」の説明 (押すと開き、もう一度押すか外側を押すと閉じる。同時に開くのは 1 つ) ----
let helpOpen = null;
document.addEventListener("click", (e) => {
  const b = e.target.closest("button.help");
  const bub = $("bubble");
  if (!b || b === helpOpen) {
    bub.hidden = true;
    helpOpen = null;
    return;
  }
  bub.textContent = "";
  for (const l of b.dataset.help.split("\n")) {
    bub.append(l === "---" ? document.createElement("hr") : Object.assign(document.createElement("div"), { textContent: l }));
  }
  bub.hidden = false;
  const r = b.getBoundingClientRect();
  const h = bub.getBoundingClientRect();
  bub.style.left = `${Math.max(4, Math.min(r.left, innerWidth - h.width - 4))}px`;
  bub.style.top = `${"above" in b.dataset ? Math.max(4, r.top - h.height - 4) : r.bottom + 4}px`;
  helpOpen = b;
});

// ---- ジャンル (「ジャンル…」でダイアログ。系統ごとに 1 行、系統の見出しで系統をまとめて ON / OFF) ----
$("genreOpen").onclick = () => $("genreDialog").showModal();
$("genreClose").onclick = () => $("genreDialog").close();
$("genreDialog").onclick = (e) => { if (e.target === $("genreDialog")) $("genreDialog").close(); };
function toggle(label, pressed, onclick, cls = "") {
  const b = document.createElement("button");
  b.type = "button";
  b.className = `toggle ${cls}`;
  b.textContent = label;
  b.setAttribute("aria-pressed", pressed);
  b.onclick = onclick;
  return b;
}
function renderGenres() {
  const rows = $("genreRows");
  rows.textContent = "";
  const all = groups.flatMap((g) => g.genres);
  for (const g of groups) {
    const on = g.genres.filter((x) => enabled.has(x.id)).length;
    const row = document.createElement("div");
    row.className = "grp";
    row.append(toggle(`${g.group} ${on}/${g.genres.length}`, on === g.genres.length, () => {
      const set = on !== g.genres.length;
      for (const x of g.genres) set ? enabled.add(x.id) : enabled.delete(x.id);
      changed();
    }, "group"));
    const chips = document.createElement("div");
    chips.className = "chips";
    for (const x of g.genres) {
      chips.append(toggle(x.label, enabled.has(x.id), () => {
        enabled.has(x.id) ? enabled.delete(x.id) : enabled.add(x.id);
        changed();
      }));
    }
    row.append(chips);
    rows.append(row);
  }
  // 設定のカードのまとめ (デスクトップ版の genre_summary と同じ形)
  const n = enabled.size;
  $("genreSummary").textContent = n === 0 || n === all.length
    ? `全ジャンル (${all.length})`
    : `${n}/${all.length}: ${all.filter((x) => enabled.has(x.id)).map((x) => x.label).join(", ")}`;
}
function changed() {
  saved.genres = [...enabled];
  save();
  sendOptions();
  renderGenres();
}

// ---- 状態の表示 ----
let done = null; // 終わったつなぎの数 (増えたら曲の切れ目)
function show(s) {
  st = s;
  if (done !== null && s.done > done) hook.onBoundary?.();
  done = s.done;
  globalThis.infinityBgmStatus = s; // 確かめ用 (開発者ツールで状態と音切れの数 underruns を見る)
  const a = s.a, b = s.b;
  $("aTitle").textContent = a ? a.title : "-";
  $("aGenre").textContent = a ? a.genre : "";
  $("aLine").textContent = a ? a.line : "";
  $("aPlace").textContent = a ? a.place : "";
  $("bTitle").textContent = b ? b.title : "(未定)";
  $("bGenre").textContent = b ? b.genre : "";
  $("bLine").textContent = b ? b.line : "";
  $("foot").textContent = s.foot.text;
  $("footBar").style.width = `${s.foot.p * 100}%`;
  $("footBar").classList.toggle("tr", s.foot.tr);
  $("skip").disabled = !a || !playing || a.limit < 0;
  $("moodNote").textContent = b ? "次の次の曲から反映" : "次の曲から反映";
  // 波形を描けないとき: A の全体波形の場所の帯に位置だけ
  if (a && s.decks[0]) $("seekfill").style.width = `${(100 * s.decks[0].frame) / a.total}%`;
  if (s.error) $("error").textContent = `エラー: ${s.error}`;
}

worker.onmessage = (e) => {
  const m = e.data;
  if (m.type === "status") show(m.s);
  else if (m.type === "genres") {
    groups = m.groups;
    const ids = new Set(groups.flatMap((g) => g.genres.map((x) => x.id)));
    enabled = new Set([...enabled].filter((x) => ids.has(x))); // 消えたジャンルの名前は落とす
    renderGenres();
  } else if (m.type === "error") $("error").textContent = `エラー: ${m.msg}`;
};
worker.onerror = (e) => { $("error").textContent = `エラー: ${e.message}`; };
