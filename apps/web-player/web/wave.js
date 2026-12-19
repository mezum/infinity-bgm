// 波形の Worker: 画面の canvas を OffscreenCanvas で受け取り、再生中の曲の全体の波形と再生位置を描く
// (メインスレッドと音の Worker に負荷を掛けない)。player.js が OffscreenCanvas を使えないときは起動しない。
// worker.js から直接 (MessagePort): 曲ごとに { peaks: [全体, 低域] の組, total, sections }、約 10 回 / 秒 { pos, speed, playing, t }
let cv, ctx, bg;
let song = null;
let at = null;
let size = { w: 300, h: 64, dpr: 1 };

// 曲の波形を 1 度だけ描いておく (毎フレームは貼って位置を足すだけ)
function build() {
  if (!cv) return;
  cv.width = Math.max(1, Math.round(size.w * size.dpr));
  cv.height = Math.max(1, Math.round(size.h * size.dpr));
  bg = null;
  if (!song) return;
  const { width: W, height: H } = cv;
  bg = new OffscreenCanvas(W, H);
  const g = bg.getContext("2d");
  const n = song.peaks.length / 2;
  const mid = H / 2;
  for (let x = 0; x < W; x++) {
    const i0 = Math.floor((x / W) * n);
    const i1 = Math.max(i0 + 1, Math.floor(((x + 1) / W) * n));
    let p = 0, lo = 0;
    for (let i = i0; i < i1 && i < n; i++) {
      p = Math.max(p, song.peaks[2 * i]);
      lo = Math.max(lo, song.peaks[2 * i + 1]);
    }
    g.fillStyle = "#4fc3f7";
    g.fillRect(x, mid - p * mid, 1, Math.max(1, 2 * p * mid));
    g.fillStyle = "#1e6fa8";
    g.fillRect(x, mid - lo * mid, 1, Math.max(1, 2 * lo * mid));
  }
  g.fillStyle = "rgba(255,255,255,.25)";
  for (const s of song.sections) g.fillRect(Math.round((s / song.total) * W), 0, Math.max(1, size.dpr), H);
}

function draw() {
  if (!ctx) return;
  const { width: W, height: H } = cv;
  ctx.clearRect(0, 0, W, H);
  if (!bg || !at) return;
  // 前の知らせからの経過で位置を進める (知らせは約 10 回 / 秒なので、その間を滑らかに)
  const now = performance.timeOrigin + performance.now();
  const pos = at.playing ? at.pos + Math.min(now - at.t, 500) * 48 * at.speed : at.pos;
  const x = Math.min(W, (pos / song.total) * W);
  ctx.globalAlpha = 0.35;
  ctx.drawImage(bg, 0, 0);
  ctx.globalAlpha = 1;
  ctx.drawImage(bg, 0, 0, x, H, 0, 0, x, H);
  ctx.fillStyle = "#fff";
  ctx.fillRect(Math.round(x), 0, Math.max(1, size.dpr), H);
}

const loop = () => {
  draw();
  self.requestAnimationFrame ? requestAnimationFrame(loop) : setTimeout(loop, 33);
};

onmessage = (e) => {
  const m = e.data;
  if (m.canvas) {
    cv = m.canvas;
    ctx = cv.getContext("2d");
    m.port.onmessage = (ev) => {
      if (ev.data.peaks) {
        song = ev.data;
        build();
      } else at = ev.data;
    };
    loop();
  }
  if (m.size) {
    size = m.size;
    build();
  }
};
