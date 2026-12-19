// AudioWorklet: worker.js のミキサーが送る PCM の塊 (Float32Array、48 kHz のインターリーブのステレオ) を順に出すだけ。
// 音量と一時停止はここで掛ける (すぐ効く)。一時停止はフェードアウトしきったら塊を読み進めない (曲の位置も止まる)。
// 塊を 1 つ出し終える (か捨てる) たびに worker へ { done: 数, under: 足りなかったフレーム数 } を返す (worker が先行の量を数える)。
// メーター: 画面が { meter: true } の間だけ、出力へ書いた音 (音量の後) の peak と RMS を L/R 別に 50 ms ごとに測って
// 画面へ { meter: [peak L, peak R, RMS L, RMS R] } を送る (デスクトップ版のエンジンの Meter と同じ間隔)
class Out extends AudioWorkletProcessor {
  constructor() {
    super();
    this.q = [];
    this.off = 0;
    this.vol = 0.64;
    this.playing = false;
    this.g = 0;
    this.k = 1 - Math.exp(-1 / (0.01 * sampleRate)); // 約 10 ms で寄せる
    this.under = 0;
    this.got = false;
    this.meter = false;
    this.mWin = Math.round(0.05 * sampleRate);
    this.mReset();
    this.port.onmessage = (e) => {
      const m = e.data;
      if (m.audio) {
        this.audio = m.audio;
        this.audio.onmessage = (ev) => {
          if (ev.data === "flush") {
            // シーク: 先行して受け取った分を捨てる (worker はこの後に送る塊から新しい位置)
            const n = this.q.length;
            this.q = [];
            this.off = 0;
            this.audio.postMessage({ done: n, under: 0 });
          } else {
            this.q.push(ev.data);
            this.got = true;
          }
        };
      }
      if ("vol" in m) this.vol = m.vol;
      if ("playing" in m) this.playing = m.playing;
      if ("meter" in m) {
        this.meter = m.meter;
        this.mReset();
      }
    };
  }

  mReset() {
    this.pk = [0, 0];
    this.sq = [0, 0];
    this.mN = 0;
  }

  process(_, outputs) {
    const [l, r] = outputs[0];
    let done = 0;
    for (let i = 0; i < l.length; i++) {
      this.g += ((this.playing ? this.vol : 0) - this.g) * this.k;
      if (!this.playing && this.g < 1e-4) {
        l[i] = r[i] = this.g = 0;
        continue;
      }
      const c = this.q[0];
      if (!c) {
        l[i] = r[i] = 0;
        if (this.got) this.under++; // 最初の塊が届く前 (1 曲目の描画待ち) は音切れに数えない
        continue;
      }
      l[i] = c[this.off] * this.g;
      r[i] = c[this.off + 1] * this.g;
      this.off += 2;
      if (this.off >= c.length) {
        this.q.shift();
        this.off = 0;
        done++;
      }
    }
    if (this.meter) {
      for (let i = 0; i < l.length; i++) {
        const a = l[i], b = r[i];
        this.pk[0] = Math.max(this.pk[0], Math.abs(a));
        this.pk[1] = Math.max(this.pk[1], Math.abs(b));
        this.sq[0] += a * a;
        this.sq[1] += b * b;
        if (++this.mN >= this.mWin) {
          this.port.postMessage({ meter: [this.pk[0], this.pk[1], Math.sqrt(this.sq[0] / this.mN), Math.sqrt(this.sq[1] / this.mN)] });
          this.mReset();
        }
      }
    }
    if (done && this.audio) {
      this.audio.postMessage({ done, under: this.under });
      this.under = 0;
    }
    return true;
  }
}
registerProcessor("infinity-bgm-out", Out);
