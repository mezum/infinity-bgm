// Worker (1 つ、単スレッド): infinity-bgm.wasm で作曲・描画・DJ のミキサーを回す (docs/web_player.md の 16 章)。
// - ミキサー: AudioWorklet に先行して送ってある量が LEAD 秒を切ったら、CHUNK フレームずつ作って送る (MessagePort、転送)。
//   AudioWorklet が塊を出し終えるたびに知らせてくるので、それを合図に補う (タイマーに頼らない。タブが裏でも回る)。
// - 描画: 合間に次の曲を少しずつ描く。1 区切りは BLOCK_MS ほどに収め、ミキサーの番を遅らせない。
//   描く速さはネイティブの再生エンジンと同じ考え方 (engine.rs の render_duty): 次の曲が要る時刻 − READY_MARGIN 秒を
//   READY_SAFETY で割った時間で描き終えるペースに落とす (下限 RENDER_DUTY)。間に合わなければ全速。
//   それでも間に合わなければ、DJ のミキサーが今の曲をループして待つ (ネイティブと同じ。音は途切れない)。
const CHUNK = 1024;
const SR = 48000;
const LEAD = 1.0;
const BLOCK_MS = 20;
const RENDER_DUTY = 0.15;
const READY_MARGIN = 15;
const READY_SAFETY = 1.5;
const STATUS_MS = 100;

let w; // wasm の export
let audio = null; // AudioWorklet へのポート
let wave = null; // 波形の Worker へのポート
let inflight = 0; // 送ってまだ出し終えていない塊の数
let stale = 0; // シークで捨てさせた古い塊のうち、まだ知らせの来ていない数 (知らせはまずこれに充てる)
let hasSong = false;
let playing = false;
let block = 2048; // 描画の 1 区切りのフレーム数 (BLOCK_MS に合わせて変える)
let busy = 0; // いま描いている曲に掛けた時間 (ms)
let lastStatus = 0;
let sent = new Set(); // 波形の Worker へ送った曲の波形の id
let underruns = 0;
let timer = null;
const wake = new MessageChannel(); // 待たずに次の区切りへ (setTimeout(0) は遅らされることがある)
wake.port1.onmessage = () => tick();

const text = (p, n) => new TextDecoder().decode(new Uint8Array(w.memory.buffer, p, n));
const json = (p) => JSON.parse(text(p, w.out_len()));

function fail(e) {
  // wasm のパニックは理由を残さず止まる (immediate-abort。docs/web_player.md 19 章)
  const msg = e instanceof WebAssembly.RuntimeError
    ? "予期しないエラーで止まりました。ページを再読み込みしてください"
    : String(e && e.message || e);
  postMessage({ type: "error", msg });
}

// 文字列を wasm の inbuf に書いて長さを返す
function put(s) {
  const b = new TextEncoder().encode(s);
  const p = w.inbuf(b.length); // 先に場所を取る (メモリが伸びると前に作った view は使えない)
  new Uint8Array(w.memory.buffer, p, b.length).set(b);
  return b.length;
}

function setOptions(genres, mood) {
  w.set_options(put(genres.join(",")), mood);
}

// 送ってある量が LEAD 秒を切っていたら補う
function pump() {
  if (!audio || !hasSong) return;
  while (inflight * CHUNK < LEAD * SR) {
    const c = new Float32Array(w.memory.buffer, w.mix(CHUNK), CHUNK * 2).slice();
    audio.postMessage(c, [c.buffer]);
    inflight++;
  }
}

// 状態を画面へ (約 10 回 / 秒)。位置は先行して送ってある分だけ戻した「聞こえている」位置。
// 波形の Worker へは、デッキの位置と、新しい曲の波形 (曲ごとに 1 回) を直接送る
function status(force) {
  const now = performance.now();
  if (!force && now - lastStatus < STATUS_MS) return;
  lastStatus = now;
  const s = json(w.status(inflight * CHUNK));
  if (wave) {
    s.decks.forEach((d, i) => {
      if (!d || sent.has(d.id)) return;
      sent.add(d.id);
      const peaks = new Float32Array(w.memory.buffer, w.wave(i), w.wave_len(i) * 2).slice();
      const marks = json(w.wave_marks(i));
      wave.postMessage({ id: d.id, peaks, marks }, [peaks.buffer]);
    });
    // 出ていった曲は忘れる (id はメモリの位置なので、後の曲が同じ値になることがある)
    sent = new Set(s.decks.filter(Boolean).map((d) => d.id));
    wave.postMessage({ decks: s.decks, playing: playing && audio !== null, t: performance.timeOrigin + now });
  }
  s.underruns = underruns;
  postMessage({ type: "status", s });
}

function tick() {
  timer = null;
  try {
    pump();
    const t0 = performance.now();
    const r = w.work(block);
    const dt = performance.now() - t0;
    if (r === 1) {
      busy += dt;
      // 1 区切りが BLOCK_MS ほどになるよう区切りの長さを変える
      block = Math.max(256, Math.min(16384, Math.round(block * BLOCK_MS / Math.max(dt, 0.5))));
    }
    if (r === 2) {
      hasSong = true;
      busy = 0;
      status(true);
    }
    pump();
    status(false);
    if (r === 0) {
      timer = setTimeout(tick, 200); // 次の曲は要らない: ときどき見に来る (ミキサーは塊の知らせで回る)
    } else if (r === 1) {
      // engine.rs の render_duty と同じ: 残りの描画の時間 rest を、要る時刻までの余裕 avail で描き終える割合
      const p = Math.max(w.progress(), 1e-3);
      const rest = busy / p * (1 - p) / 1000;
      const avail = (w.need_in() - READY_MARGIN) / READY_SAFETY;
      const duty = avail <= 0 ? 1 : Math.min(1, Math.max(RENDER_DUTY, rest / avail));
      const sleep = dt * (1 / duty - 1);
      if (sleep >= 4) timer = setTimeout(tick, sleep);
      else wake.port2.postMessage(0);
    } else wake.port2.postMessage(0);
  } catch (e) {
    fail(e);
  }
}

// 区切りを待たずに次を回す (眠っていたら起こす)
function kick() {
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
    wake.port2.postMessage(0);
  }
}

// wasm を読み終わる前に来た画面の操作。init の終わりに順に流す
const NEEDS_WASM = ["options", "skip", "regen", "transition", "seek"];
const held = [];

onmessage = async (e) => {
  const m = e.data;
  if (!w && NEEDS_WASM.includes(m.type)) {
    held.push(e);
    return;
  }
  try {
    switch (m.type) {
      case "init": {
        const res = await fetch(m.wasm);
        if (!res.ok) throw new Error(`プレイヤーを読み込めません (HTTP ${res.status})。ページを再読み込みしてください`);
        const buf = await res.arrayBuffer();
        w = (await WebAssembly.instantiate(buf, {})).instance.exports;
        w.init(m.seed[0], m.seed[1]);
        setOptions(m.genres, m.mood);
        if (m.restore) {
          // 最初の曲を前の曲のジャンルとシードで作り直す (開発用サーバの再読み込みのあと)
          w.restore(put(m.restore.genre), Math.floor(m.restore.seed / 2 ** 32), m.restore.seed >>> 0);
        }
        w.set_transition(put(m.transition));
        postMessage({ type: "genres", groups: json(w.genres()) });
        postMessage({ type: "transitions", kinds: json(w.transitions()) });
        for (const h of held.splice(0)) onmessage(h);
        wake.port2.postMessage(0);
        break;
      }
      case "options":
        setOptions(m.genres, m.mood);
        kick();
        break;
      case "audio":
        audio = m.port;
        audio.onmessage = (ev) => {
          const old = Math.min(stale, ev.data.done);
          stale -= old;
          inflight -= ev.data.done - old;
          if (hasSong && playing) underruns += ev.data.under;
          pump();
        };
        pump();
        break;
      case "wave":
        wave = m.port;
        sent = new Set(); // 新しい波形の Worker に今の曲を送り直す
        break;
      case "playing":
        playing = m.v;
        if (w) status(true); // 再読み込みの直後は wasm を読む前に来ることがある
        break;
      case "skip":
        w.skip();
        kick();
        status(true);
        break;
      case "regen":
        // 次の曲を捨てる (描きかけなら中断)。次の曲は次の区切りから作り直す
        if (w.regenerate()) busy = 0;
        kick();
        status(true);
        break;
      case "transition":
        w.set_transition(put(m.name));
        status(true);
        break;
      case "seek":
        // 先行して送ってある分 (まだ聞こえていない) を捨て、聞こえている位置から飛ぶ (ネイティブの SeekTo と同じ)
        // 捨てる分は数え直さずに新しい塊をすぐ送る (AudioWorklet が空になって途切れないように)
        if (w.seek(m.frame, inflight * CHUNK) && audio && inflight > 0) {
          audio.postMessage("flush");
          stale += inflight;
          inflight = 0;
        }
        pump();
        status(true);
        break;
    }
  } catch (err) {
    fail(err);
  }
};
