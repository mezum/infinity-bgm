// 画面 (メインスレッド): worker.js (作曲・描画・ミキサー) と AudioWorklet (worklet.js)、波形の Worker (wave.js) をつなぐ。
// 並びと文言はデスクトップ版 (apps/player の GUI) に合わせる。ここでは重い処理をしない。
// 保存するのは音量・ジャンルの選択・テーマ・つなぎ方 (localStorage)。パスはすべてこのファイルからの相対
const V = "__VERSION__";
const url = (f) => new URL(`./${f}?v=${V}`, import.meta.url).href;
const $ = (id) => document.getElementById(id);
const KEY = "infinity-bgm/web-player";
let saved = {};
try { saved = JSON.parse(localStorage.getItem(KEY)) || {}; } catch {}
const save = () => { try { localStorage.setItem(KEY, JSON.stringify({ volume: saved.volume, genres: saved.genres, theme: saved.theme, transition: saved.transition })); } catch {} };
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
worker.postMessage({ type: "init", wasm: url("infinity-bgm.wasm"), seed: [seed[0], seed[1]], genres: [...enabled], mood: mood(), transition: saved.transition ?? "", restore: first });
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
    node.port.onmessage = (e) => { level = e.data.meter; meterDraw ||= requestAnimationFrame(drawMeter); };
    meterSync();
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

// ---- メーター (L/R): AudioWorklet が出力へ書いた音の peak・RMS を 50 ms ごとに送ってくる (デスクトップ版のエンジンと同じ間隔)。
// 画面へは次の描画のときに反映する。波形を畳んでいる・タブが裏のときは測るのも止める ----
let level = null, meterDraw = 0;
// リニア振幅 → 高さ (-60〜0 dBFS を 0〜1、1/200 に丸める。デスクトップ版の meter_unit)
const unit = (x) => Math.round(Math.min(1, Math.max(0, (20 * Math.log10(x + 1e-9) + 60) / 60)) * 200) / 200;
function drawMeter() {
  meterDraw = 0;
  const l = level ?? [0, 0, 0, 0];
  [$("meterL"), $("meterR")].forEach((m, c) => {
    const p = unit(l[c]);
    m.style.height = `${p * 100}%`;
    m.firstElementChild.style.height = `${Math.min(1, unit(l[c + 2]) / Math.max(p, 1e-6)) * 100}%`;
  });
}
function meterSync() {
  const on = !$("viz").classList.contains("closed") && !document.hidden;
  node?.port.postMessage({ meter: on });
  if (!on) { level = null; drawMeter(); }
}
document.addEventListener("visibilitychange", meterSync);

// ---- 次の曲の操作: 作り直す (つなぎの最中は押せない)、つなぎ方 (自動 + 登録されている種類。選択は保存する) ----
$("regen").onclick = () => worker.postMessage({ type: "regen" });
$("transition").onchange = () => {
  saved.transition = $("transition").value;
  save();
  worker.postMessage({ type: "transition", name: saved.transition });
};

// ---- テーマ (システムの設定の「設定…」。既定はダーク。システムに従うは OS の設定の変化にも追従) ----
// 色は style.css のカスタムプロパティだけが持つ。波形の Worker へは、いまのテーマで解決した値を読んで渡す
const WAVE_COLORS = ["wave-bg", "wave-peak", "wave-low", "wave-grid", "wave-section", "playhead", "wave-label", "overview", "cue-0", "cue-1", "cue-text"];
function waveColors() {
  const probe = document.body.appendChild(document.createElement("i"));
  const c = {};
  for (const n of WAVE_COLORS) {
    probe.style.color = `var(--${n})`;
    c[n] = getComputedStyle(probe).color;
  }
  probe.remove();
  return c;
}
function setTheme(t) {
  document.documentElement.dataset.theme = t;
  waveWorker?.postMessage({ colors: waveColors() });
}
$("theme").value = ["system", "light"].includes(saved.theme) ? saved.theme : "dark";
setTheme($("theme").value);
$("theme").onchange = () => {
  saved.theme = $("theme").value;
  save();
  setTheme(saved.theme);
};
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => setTheme($("theme").value));
$("settingsOpen").onclick = () => $("settingsDialog").showModal();
$("settingsClose").onclick = () => $("settingsDialog").close();
$("settingsDialog").onclick = (e) => { if (e.target === $("settingsDialog")) $("settingsDialog").close(); };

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
  waveWorker.postMessage({ canvas: off, port: ch.port2, colors: waveColors() }, [off, ch.port2]);
  worker.postMessage({ type: "wave", port: ch.port1 }, [ch.port1]);
  layout();
}
function layout() {
  const r = $("panel").getBoundingClientRect();
  const g = geom(r.width, r.height)[0];
  Object.assign($("seekbar").style, { left: "0", width: "100%", top: `${g.oy}px`, height: `${g.oh}px` });
  Object.assign($("refused").style, { left: `${Math.round(r.width / 2 + 12)}px`, top: `${Math.round(g.zh / 2 - 6)}px` });
  // 波形の中の文字 (A/B・CUE の札) はデスクトップ版の px を本文 (13 px = 1rem) と同じ比で大きくする
  const fs = parseFloat(getComputedStyle(document.documentElement).fontSize) / 13;
  waveWorker?.postMessage({ size: { w: r.width, h: r.height, dpr: devicePixelRatio || 1, fs } });
}
new ResizeObserver(layout).observe($("panel"));
$("fold").onclick = () => {
  const open = !$("viz").classList.toggle("closed");
  $("fold").setAttribute("aria-expanded", open);
  setWave(open);
  meterSync();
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

// ---- 吹き出し: 「?」とジャンルのタグ (data-help) は押すと開き、もう一度押す・外側を押す・Esc で閉じる (同時に開くのは 1 つ)。
// 「Web 版では使えません」(.tip の data-tip) は乗せる・フォーカスで出す。下に出す (data-above は上)。入らなければ反対側へ ----
let helpOpen = null;
function place(bub, el, text, above) {
  bub.textContent = "";
  for (const l of text.split("\n")) {
    bub.append(l === "---" ? document.createElement("hr") : Object.assign(document.createElement("div"), { textContent: l }));
  }
  bub.hidden = false;
  const r = el.getBoundingClientRect();
  const h = bub.getBoundingClientRect();
  const up = above ? r.top - h.height - 4 >= 4 : r.bottom + 4 + h.height > innerHeight - 4 && r.top - h.height - 4 >= 4;
  bub.style.left = `${Math.max(4, Math.min(r.left, innerWidth - h.width - 4))}px`;
  bub.style.top = `${up ? r.top - h.height - 4 : r.bottom + 4}px`;
}
function closeHelp() {
  $("bubble").hidden = true;
  helpOpen = null;
}
document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-help]");
  if (!b || b === helpOpen) return closeHelp();
  // ダイアログの中の「?」は、吹き出しをダイアログの上 (最前面) に出すためダイアログの中へ移す
  (b.closest("dialog") ?? document.body).append($("bubble"));
  place($("bubble"), b, b.dataset.help, "above" in b.dataset);
  helpOpen = b;
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && helpOpen) {
    e.preventDefault(); // ダイアログを閉じずに吹き出しだけ閉じる
    const b = helpOpen;
    closeHelp();
    b.focus();
  }
});
const showTip = (e) => {
  const t = e.target.closest?.(".tip");
  if (!t) return;
  (t.closest("dialog") ?? document.body).append($("tip"));
  place($("tip"), t, t.dataset.tip, false);
};
const hideTip = (e) => { if (e.target.closest?.(".tip")) $("tip").hidden = true; };
document.addEventListener("pointerover", showTip);
document.addEventListener("pointerout", hideTip);
document.addEventListener("focusin", showTip);
document.addEventListener("focusout", hideTip);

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

// ジャンルのタグ: 押すとそのジャンルの特徴の説明 (文は wasm のジャンルの定義から。説明が無ければ押せない)
let blurbs = new Map();
function setBadge(el, label) {
  if (el.textContent === label) return;
  if (helpOpen === el) closeHelp();
  el.textContent = label;
  const b = blurbs.get(label);
  if (b) el.dataset.help = b;
  else delete el.dataset.help;
  el.tabIndex = b ? 0 : -1;
  el.setAttribute("aria-label", b ? `${label} (押すと説明)` : label);
}

// ---- 状態の表示 ----
let errorTimer = 0;
let done = null; // 終わったつなぎの数 (増えたら曲の切れ目)
function show(s) {
  st = s;
  if (done !== null && s.done > done) hook.onBoundary?.();
  done = s.done;
  globalThis.infinityBgmStatus = s; // 確かめ用 (開発者ツールで状態と音切れの数 underruns を見る)
  const a = s.a, b = s.b;
  $("aTitle").textContent = a ? a.title : "-";
  setBadge($("aGenre"), a ? a.genre : "");
  $("aLine").textContent = a ? a.line : "";
  $("aPlace").textContent = a ? a.place : "";
  $("bTitle").textContent = b ? b.title : "(未定)";
  setBadge($("bGenre"), b ? b.genre : "");
  $("bLine").textContent = b ? b.line : "";
  $("foot").textContent = s.foot.text;
  $("footBar").style.width = `${s.foot.p * 100}%`;
  $("footBar").classList.toggle("tr", s.foot.tr);
  $("skip").disabled = !a || !playing || a.limit < 0;
  $("regen").disabled = !s.regen;
  $("loadText").textContent = `出力 Web Audio (48000 Hz) · アンダーラン ${s.underruns}`;
  $("moodNote").textContent = b ? "次の次の曲から反映" : "次の曲から反映";
  // 波形を描けないとき: A の全体波形の場所の帯に位置だけ
  if (a && s.decks[0]) $("seekfill").style.width = `${(100 * s.decks[0].frame) / a.total}%`;
  if (s.error) {
    // 曲のエラーは次の曲で再挑戦するので 30 秒で消す (engine.rs の NOTICE と同じ)。止まったときのエラー (m.type === "error") は残す
    const t = $("error").textContent = `エラー: ${s.error}`;
    clearTimeout(errorTimer);
    errorTimer = setTimeout(() => { if ($("error").textContent === t) $("error").textContent = ""; }, 30000);
  }
}

worker.onmessage = (e) => {
  const m = e.data;
  if (m.type === "status") show(m.s);
  else if (m.type === "genres") {
    groups = m.groups;
    blurbs = new Map(groups.flatMap((g) => g.genres.map((x) => [x.label, x.blurb])).filter((x) => x[1]));
    const ids = new Set(groups.flatMap((g) => g.genres.map((x) => x.id)));
    enabled = new Set([...enabled].filter((x) => ids.has(x))); // 消えたジャンルの名前は落とす
    renderGenres();
  } else if (m.type === "transitions") {
    for (const k of m.kinds) $("transition").append(new Option(k.label, k.name));
    $("transition").value = saved.transition ?? "";
    if ($("transition").selectedIndex < 0) $("transition").value = ""; // 無くなった種類は自動に
  } else if (m.type === "error") $("error").textContent = `エラー: ${m.msg}`;
};
worker.onerror = (e) => { $("error").textContent = `エラー: ${e.message}`; };
