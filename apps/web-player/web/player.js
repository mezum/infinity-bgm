// 画面 (メインスレッド): worker.js (作曲・描画・ミキサー) と AudioWorklet (worklet.js)、波形の Worker (wave.js) をつなぐ。
// ここでは重い処理をしない。保存するのは音量とジャンルの選択だけ (localStorage)。パスはすべてこのファイルからの相対
const V = "__VERSION__";
const url = (f) => new URL(`./${f}?v=${V}`, import.meta.url).href;
const $ = (id) => document.getElementById(id);
const KEY = "infinity-bgm/web-player";
let saved = {};
try { saved = JSON.parse(localStorage.getItem(KEY)) || {}; } catch {}
const save = () => { try { localStorage.setItem(KEY, JSON.stringify(saved)); } catch {} };

let groups = [];
let enabled = new Set(saved.genres || []); // 空 = 全ジャンル (ネイティブの GUI と同じ)
let ctx = null, node = null, playing = false, st = null;
let waveWorker = null;

const worker = new Worker(url("worker.js"));
const seed = crypto.getRandomValues(new Uint32Array(2));
const mood = () => Number($("mood").value);
const genreList = () => [...enabled];
worker.postMessage({ type: "init", wasm: url("infinity-bgm.wasm"), seed: [seed[0], seed[1]], genres: genreList(), mood: mood() });
const sendOptions = () => worker.postMessage({ type: "options", genres: genreList(), mood: mood() });

// 音量 (0〜100 の 2 乗で、小さい音量を細かく)
$("volume").value = saved.volume ?? 80;
const vol = () => (Number($("volume").value) / 100) ** 2;
$("volume").oninput = () => {
  saved.volume = Number($("volume").value);
  save();
  node?.port.postMessage({ vol: vol() });
};

// 再生 / 一時停止。AudioContext はクリックの中で作る (自動再生の制限)。描画は 48 kHz 固定
$("play").onclick = async () => {
  if (!ctx) {
    ctx = new AudioContext({ sampleRate: 48000, latencyHint: "playback" });
    ctx.resume();
    try {
      await ctx.audioWorklet.addModule(url("worklet.js"));
    } catch (e) {
      $("error").textContent = `AudioWorklet を使えません: ${e}`;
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
  $("play").textContent = playing ? "一時停止" : "再生";
};
$("skip").onclick = () => worker.postMessage({ type: "skip" });
$("mood").onchange = sendOptions;

// タイムラインのクリック・ドラッグでシーク (描き終えた再生中の曲の中。次の繋ぎの少し手前まで)
const seekAt = (e) => {
  const s = st?.song;
  if (!s || s.limit < 0) return;
  const r = $("timeline").getBoundingClientRect();
  const f = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * s.total;
  worker.postMessage({ type: "seek", frame: Math.min(f, s.limit) });
};
$("timeline").onpointerdown = (e) => {
  $("timeline").setPointerCapture(e.pointerId);
  seekAt(e);
};
$("timeline").onpointerup = seekAt;

// 波形: OffscreenCanvas を波形の Worker に渡して描く。使えない・切ったときは帯の塗りだけ
function setWave(on) {
  waveWorker?.terminate();
  waveWorker = null;
  $("timeline").querySelector("canvas")?.remove();
  $("timeline").classList.toggle("wave-on", false);
  if (!on || !("transferControlToOffscreen" in HTMLCanvasElement.prototype)) return;
  const cv = document.createElement("canvas");
  $("timeline").prepend(cv);
  const off = cv.transferControlToOffscreen();
  waveWorker = new Worker(url("wave.js"));
  const ch = new MessageChannel(); // worker.js → wave.js を直接
  waveWorker.postMessage({ canvas: off, port: ch.port2 }, [off, ch.port2]);
  worker.postMessage({ type: "wave", port: ch.port1 }, [ch.port1]);
  const resize = () => {
    const r = cv.getBoundingClientRect();
    waveWorker?.postMessage({ size: { w: r.width, h: r.height, dpr: devicePixelRatio || 1 } });
  };
  new ResizeObserver(resize).observe(cv);
  resize();
  $("timeline").classList.toggle("wave-on", true);
}
$("wave").onchange = () => setWave($("wave").checked);
if (!("transferControlToOffscreen" in HTMLCanvasElement.prototype)) {
  $("wave").checked = false;
  $("wave").disabled = true;
  $("wave").parentElement.title = "このブラウザは OffscreenCanvas を使えないので波形を出しません";
}
setWave($("wave").checked);

// ジャンルの選択 (系統ごと。系統の行のチェックでまとめて切り替え)
function renderGenres() {
  const root = $("genres");
  root.textContent = "";
  for (const g of groups) {
    const d = document.createElement("details");
    const sum = document.createElement("summary");
    const all = document.createElement("input");
    all.type = "checkbox";
    const on = g.genres.filter((x) => enabled.has(x.id)).length;
    all.checked = on === g.genres.length;
    all.indeterminate = on > 0 && on < g.genres.length;
    all.onclick = (e) => e.stopPropagation();
    all.onchange = () => {
      for (const x of g.genres) all.checked ? enabled.add(x.id) : enabled.delete(x.id);
      changed();
    };
    sum.append(all, ` ${g.group} (${on}/${g.genres.length})`);
    const list = document.createElement("div");
    list.className = "list";
    for (const x of g.genres) {
      const l = document.createElement("label");
      const c = document.createElement("input");
      c.type = "checkbox";
      c.checked = enabled.has(x.id);
      c.onchange = () => {
        c.checked ? enabled.add(x.id) : enabled.delete(x.id);
        changed();
      };
      l.append(c, ` ${x.label}`);
      list.append(l);
    }
    d.append(sum, list);
    root.append(d);
  }
  const note = document.createElement("div");
  note.className = "small muted";
  note.textContent = enabled.size ? `${enabled.size} ジャンルから選びます` : "どれも選ばないときは全ジャンルから選びます";
  root.append(note);
}
function changed() {
  saved.genres = [...enabled];
  save();
  sendOptions();
  renderGenres();
}

const mmss = (f) => {
  const t = Math.max(0, Math.floor(f / 48000));
  return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, "0")}`;
};

function show(s) {
  st = s;
  globalThis.infinityBgmStatus = s; // 確かめ用 (開発者ツールで状態と音切れの数 underruns を見る)
  const g = s.song;
  if (g) {
    $("title").textContent = g.title;
    const m = g.mood === null ? "" : ` · 明るさ ${g.mood >= 0 ? "+" : ""}${g.mood.toFixed(1)}`;
    $("meta").textContent = `${g.genre} · ${g.bpm.toFixed(g.speed === 1 ? 0 : 1)} bpm · ${g.key}${m}`;
    $("place").textContent = s.transition ? "つなぎ中" : g.section || "-";
    $("time").textContent = `${mmss(g.pos)} / ${mmss(g.total)}`;
    $("fill").style.width = `${(100 * g.pos) / g.total}%`;
    $("locked").style.width = g.limit < 0 ? "100%" : `${100 - (100 * g.limit) / g.total}%`;
    $("timeline").style.cursor = g.limit < 0 ? "default" : "pointer";
    $("skip").disabled = !playing;
  } else if (s.next) {
    $("title").textContent = `1 曲目を準備中… ${Math.round(s.next.progress * 100)}%`;
  }
  const n = s.next;
  $("next").textContent = !n ? "" : n.progress < 1 ? `次: ${n.title} (描画中 ${Math.round(n.progress * 100)}%)` : `次: ${n.title}`;
  if (s.error) $("error").textContent = s.error;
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
