// 波形の Worker: 画面の canvas を OffscreenCanvas で受け取り、デスクトップ版 (apps/player/src/ui.rs の deck_panel) と同じ
// 2 デッキの波形を描く (メインスレッドと音の Worker に負荷を掛けない)。player.js が OffscreenCanvas を使えないとき・畳んだときは動かない。
// - 拡大波形: 中央の白線が再生ヘッドで、右から左へ流れる。790 px で 14 秒 (幅で 6〜24 秒)。青 = 全体、橙 = 低域 (約 150 Hz 以下)、
//   白の全高の線 = 小節頭、上下の短い目盛り = 拍、黄 = セクション、CUE (A は赤の OUT / END、B は緑の IN)
// - 全体波形 (各デッキの下の高さ 14 px の帯): 曲全体 (灰)、セクション (黄)、CUE、現在位置 (白)
// 色はテーマの表 (style.css のカスタムプロパティ) を player.js が解決して { colors } で渡す。文字の大きさは { size.fs } 倍
// worker.js から直接 (MessagePort): 曲ごとに { id, peaks: [全体, 低域] の組, marks: { total, beats, bars, sections } }、
// 約 10 回 / 秒 { decks: [{ id, frame, speed, jumpy, cues }], playing, t }
const SR = 48000;
const STEP = 512; // 波形のピーク 1 点のフレーム数 (dj::WAVE_STEP)
const PX_PER_SEC = 790 / 14;
const COL = 3, MAX_COLS = 640, MAX_OVER_COLS = 1200;
let C = {}; // 色 (名前は style.css のカスタムプロパティの名前)
let cv, ctx;
let size = { w: 300, h: 240, dpr: 1, fs: 1 };
const songs = new Map(); // id → { peaks, marks, over: { w, img } }
let at = null;

// player.js と同じ並び
function geom(w, h) {
  const zh = Math.max(16, (h - 8 - 2 * (4 + 14)) / 2);
  return [0, 1].map((i) => {
    const y = i * (zh + 4 + 14 + 8);
    return { zy: y, zh, oy: y + zh + 4, oh: 14 };
  });
}

// フレーム範囲 [f0, f1) のピーク (dj::Waveform::peak)
function peak(p, f0, f1, band) {
  const n = p.length / 2;
  const i0 = Math.max(0, Math.floor(f0 / STEP)), i1 = Math.min(n, Math.ceil(f1 / STEP));
  let m = 0;
  for (let i = i0; i < i1; i++) m = Math.max(m, p[2 * i + band]);
  return m;
}

// 上下対称の塗り (cols は [中心の x, 振幅])
function envelope(g, cols, x0, x1, y, h, color) {
  if (!cols.length) return;
  const a = (v) => v * 0.92 * h / 2;
  g.beginPath();
  g.moveTo(x0, y + h / 2);
  for (const [x, v] of cols) g.lineTo(x, y + h / 2 - a(v));
  g.lineTo(x1, y + h / 2);
  for (let i = cols.length - 1; i >= 0; i--) g.lineTo(cols[i][0], y + h / 2 + a(cols[i][1]));
  g.closePath();
  g.fillStyle = color;
  g.fill();
}

// 拡大波形 (デッキ d、縦の範囲 y〜y+h、幅 w)
function zoom(d, s, i, y, h, w) {
  ctx.fillStyle = C["wave-bg"];
  ctx.fillRect(0, y, w, h);
  const secs = Math.min(24, Math.max(6, w / PX_PER_SEC));
  const sp = Math.max(d.speed, 1e-3);
  const xOf = (f) => w / 2 + (f - d.frame) / (sp * SR) / secs * w;
  const fOf = (x) => d.frame + (x - w / 2) / Math.max(w, 1) * secs * sp * SR;
  if (s) {
    // 列の区切りは曲の時間に固定した格子 (スクロールで山の高さが震えないように)
    const col = Math.max(COL, w / MAX_COLS);
    const per = Math.max(1, Math.ceil(((secs * sp * SR) / w) * col / STEP)) * STEP;
    const last = Math.ceil(s.marks.total / per);
    const k0 = Math.max(0, Math.floor(fOf(0) / per)), k1 = Math.min(last, Math.ceil(fOf(w) / per));
    for (const [band, color] of [[0, C["wave-peak"]], [1, C["wave-low"]]]) {
      const cols = [];
      for (let k = k0; k < k1; k++) cols.push([xOf(k * per + per / 2), peak(s.peaks, k * per, (k + 1) * per, band)]);
      envelope(ctx, cols, xOf(k0 * per), xOf(k1 * per), y, h, color);
    }
    const lo = fOf(0), hi = fOf(w);
    const vis = (arr, f) => { for (const v of arr) if (v >= lo && v <= hi) f(Math.round(xOf(v)), v); };
    // 拍の目盛りと小節頭の線
    const tick = Math.min(12, Math.max(4, h * 0.12));
    const bars = new Set(s.marks.bars);
    ctx.fillStyle = C["wave-grid"];
    vis(s.marks.beats, (x, f) => {
      if (bars.has(f)) ctx.fillRect(x, y, 1, h);
      else { ctx.fillRect(x, y, 1, tick); ctx.fillRect(x, y + h - tick, 1, tick); }
    });
    ctx.fillStyle = C["wave-section"];
    vis(s.marks.sections, (x) => ctx.fillRect(x, y, 2, h));
    // CUE: 縦線 + 札 (札の大きさは文字に合わせる)
    const k = size.fs;
    for (const [f, label] of d.cues) {
      const x = Math.round(xOf(f));
      if (x < -40 * k || x > w + 2) continue;
      ctx.fillStyle = C[`cue-${i}`];
      ctx.fillRect(x - 1, y, 2, h);
      ctx.fillRect(x + 1, y, 26 * k, 12 * k);
      ctx.fillStyle = C["cue-text"];
      ctx.font = `600 ${9 * k}px system-ui, sans-serif`;
      ctx.fillText(label, x + 3, y + 10 * k);
    }
  }
  ctx.fillStyle = C.playhead;
  ctx.fillRect(Math.round(w / 2) - 1, y, 2, h);
  ctx.fillStyle = C["wave-label"];
  ctx.font = `600 ${11 * size.fs}px system-ui, sans-serif`;
  ctx.fillText(i === 0 ? "A" : "B", 4, y + h - 4);
}

// 全体波形 (本体は曲と幅が変わったときだけ描き直す)
function over(d, s, i, y, h, w) {
  ctx.fillStyle = C["wave-bg"];
  ctx.fillRect(0, y, w, h);
  if (!s) return;
  const dpr = size.dpr;
  if (!s.over || s.over.w !== w || s.over.dpr !== dpr || s.over.c !== C) {
    const img = new OffscreenCanvas(Math.max(1, Math.round(w * dpr)), Math.max(1, Math.round(h * dpr)));
    const g = img.getContext("2d");
    g.scale(dpr, dpr);
    const n = Math.min(Math.floor(w), MAX_OVER_COLS);
    const per = s.marks.total / Math.max(n, 1), col = w / Math.max(n, 1);
    const cols = [];
    for (let k = 0; k < n; k++) cols.push([(k + 0.5) * col, peak(s.peaks, k * per, (k + 1) * per, 0)]);
    envelope(g, cols, 0, n * col, 0, h, C.overview);
    g.fillStyle = C["wave-section"];
    for (const f of s.marks.sections) g.fillRect(Math.round((f / s.marks.total) * w), 0, 1, h);
    s.over = { w, dpr, c: C, img };
  }
  ctx.drawImage(s.over.img, 0, y, w, h);
  const xOf = (f) => Math.min(1, Math.max(0, f / Math.max(s.marks.total, 1))) * w;
  ctx.fillStyle = C[`cue-${i}`];
  for (const [f] of d.cues) ctx.fillRect(Math.round(xOf(f)), y, 2, h);
  ctx.fillStyle = C.playhead;
  ctx.fillRect(Math.round(xOf(d.frame)), y, 2, h);
}

function draw() {
  if (!ctx) return;
  const { w, h, dpr } = size;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  const g = geom(w, h);
  const now = performance.timeOrigin + performance.now();
  for (let i = 0; i < 2; i++) {
    let d = at?.decks[i];
    // 前の知らせからの経過で位置を進める (一時停止中・スクラッチ / ロール中は進めない。最大 0.25 秒)
    if (d && at.playing && !d.jumpy) d = { ...d, frame: d.frame + Math.min(now - at.t, 250) * 48 * d.speed };
    const s = d && songs.get(d.id);
    zoom(d ?? { frame: 0, speed: 1, cues: [] }, s, i, g[i].zy, g[i].zh, w);
    if (d) over(d, s, i, g[i].oy, g[i].oh, w);
    else { ctx.fillStyle = C["wave-bg"]; ctx.fillRect(0, g[i].oy, w, g[i].oh); }
  }
}

// 30 Hz (デスクトップ版と同じ。60 Hz の表示では 2 回に 1 回)
let last = 0;
const loop = (t) => {
  if (!(t - last < 30)) { last = t; draw(); }
  self.requestAnimationFrame ? requestAnimationFrame(loop) : setTimeout(() => loop(performance.now()), 33);
};

onmessage = (e) => {
  const m = e.data;
  if (m.colors) C = m.colors;
  if (m.canvas) {
    cv = m.canvas;
    ctx = cv.getContext("2d");
    m.port.onmessage = (ev) => {
      const d = ev.data;
      if (d.peaks) songs.set(d.id, { peaks: d.peaks, marks: d.marks });
      else {
        at = d;
        // 出ていった曲を捨てる
        const ids = new Set(d.decks.filter(Boolean).map((x) => x.id));
        for (const k of songs.keys()) if (!ids.has(k)) songs.delete(k);
      }
    };
    loop(0);
  }
  if (m.size) {
    size = m.size;
    if (cv) {
      cv.width = Math.max(1, Math.round(size.w * size.dpr));
      cv.height = Math.max(1, Math.round(size.h * size.dpr));
    }
  }
};
