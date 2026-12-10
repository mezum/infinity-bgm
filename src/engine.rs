//! 再生エンジン: 作曲 / レンダリング → DJ ミキサー → リングバッファ → cpal 出力。
//!
//! スレッド構成:
//! - **ワーカー**: 供給関数 (作曲) から次の曲の譜面を受け取って保存し、スロットリングしながら
//!   レンダリングする。残りを平常速度で作ると間に合わないときだけ全速。macOS では QoS を utility に下げる
//! - **エンジン (ミキサー)**: コマンド処理、[`Dj`] で最終 PCM を作ってリングバッファへ先行書き込み、
//!   メーター・可視化・状態スナップショットの更新、ストリームの (再) オープン
//! - **cpal のコールバック**: リングバッファから読んで音量を掛けるだけ (確保・ロック・I/O なし)
//! - **UI**: [`Engine::send`] でコマンドを送り、[`Engine::status`] でスナップショットを取る
//!
//! 保持する PCM は「再生中の曲 + 次の曲」の 2 曲分と、トランジション後に作り始める 3 曲目だけ。

use crate::dj::{Dj, Song, TransitionInfo, TransitionKind};
use crate::render::{Renderer, SAMPLE_RATE};
use crate::score::{Genre, Score};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// 音を出さずに実時間より速く回す出力 (長時間の安定性確認用)
pub const NULL_DEVICE: &str = "null";
/// ワーカーが平常時に使う CPU の割合 (1 コアに対して)
const RENDER_DUTY: f64 = 0.15;
/// 平常速度で作り終える見込みにこの倍率 + 余裕秒を掛けても間に合わないなら全速にする
const URGENT_FACTOR: f64 = 1.5;
const URGENT_MARGIN: f64 = 3.0;
/// リングバッファの長さ (秒)
const RING_SECS: f64 = 0.3;
/// ミキサーが 1 回に作るフレーム数 (48 kHz)
const CHUNK: usize = 1024;
/// 状態の更新間隔
const STATUS_EVERY: Duration = Duration::from_millis(50);

// ---------------------------------------------------------------------------
// 公開 API
// ---------------------------------------------------------------------------

/// UI → エンジンのコマンド
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// 一時停止 (true) / 再生 (false)。10 ms でフェードする
    SetPaused(bool),
    /// 今すぐ (次の小節頭から) 次の曲へ繋ぐ
    Skip,
    /// マスター音量 (0〜1)
    SetVolume(f32),
    /// 次回以降のトランジションの種類 (None = 自動)
    SetTransition(Option<TransitionKind>),
    /// 譜面ファイルをキューに積む (供給関数より優先して使う)
    Enqueue(PathBuf),
    /// 出力デバイスを切り替える (None = OS の既定、[`NULL_DEVICE`] = 音を出さない)
    SetDevice(Option<String>),
    /// 可視化データ (波形・スペクトラム) を計算するか
    SetVisualizer(bool),
    /// 供給関数に渡す設定
    SetSupply(SupplyOptions),
    Quit,
}

/// 供給関数 (作曲) に渡す共有設定
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SupplyOptions {
    /// 有効なジャンル (空なら全部)
    pub genres: Vec<Genre>,
}

/// 次の曲の譜面を返す関数 (ワーカースレッドで呼ばれる)
pub type Supplier = Box<dyn FnMut(&SupplyOptions) -> Result<Score, String> + Send>;

#[derive(Debug, Clone)]
pub struct Config {
    /// 出力デバイス名 (None = OS の既定)
    pub device: Option<String>,
    /// 供給された譜面の保存先 (None = [`default_save_dir`])
    pub save_dir: Option<PathBuf>,
    pub transition: Option<TransitionKind>,
    pub volume: f32,
    /// トランジション選択の乱数シード
    pub seed: u64,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            device: None,
            save_dir: None,
            transition: None,
            volume: 0.8,
            seed: 1,
        }
    }
}

/// 状態のスナップショット (約 20 回 / 秒で更新)
#[derive(Debug, Clone, Default)]
pub struct Status {
    pub paused: bool,
    pub volume: f32,
    pub device: String,
    pub sample_rate: u32,
    pub current: Option<TrackStatus>,
    pub next: Option<TrackStatus>,
    /// レンダリング中の曲 (タイトル, 進捗 0〜1)
    pub rendering: Option<(String, f32)>,
    /// 進行中または予定のトランジション
    pub transition: Option<TransitionInfo>,
    /// 外から指定している種類 (None = 自動)
    pub forced_transition: Option<TransitionKind>,
    /// 完了したトランジションの数
    pub transitions: u64,
    /// 出力レベル (L, R。リニア。直近 50 ms)
    pub peak: [f32; 2],
    pub rms: [f32; 2],
    /// 可視化データ ([`Command::SetVisualizer`] で有効にしたときだけ)
    pub viz: Option<Viz>,
    /// リングバッファが空になった回数 (コールバック単位) と、デバイス側のオーバー / アンダーラン
    pub underruns: u64,
    pub xruns: u64,
    /// CPU 時間の目安 (1 コアに対する割合、直近 1 秒)
    pub render_cpu: f32,
    pub mixer_cpu: f32,
    /// キューに積まれた譜面の数
    pub queued: usize,
    /// 最後に保存した譜面
    pub saved: Option<PathBuf>,
    /// 最後のエラー (供給・レンダリング・デバイス)
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackStatus {
    pub title: String,
    pub genre: Genre,
    pub bpm: f64,
    /// 例 "A minor"
    pub key: String,
    /// 長さと現在位置 (秒)。位置は出力の遅延 (リングバッファ分) を差し引いた目安
    pub length: f64,
    pub position: f64,
    /// 現在のセクション (名前があれば名前、無ければ種類)
    pub section: Option<String>,
    /// 現在の小節 (1 始まり)
    pub bar: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Viz {
    /// 直近 1024 サンプル (L+R) を 256 点に間引いた波形 (-1〜1)
    pub wave: Vec<f32>,
    /// 40 Hz〜20 kHz を対数で 32 帯域に分けたレベル (dBFS)
    pub spectrum: Vec<f32>,
}

/// 再生エンジン。drop すると終了する
pub struct Engine {
    tx: Sender<Command>,
    status: Arc<Mutex<Status>>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// スレッドを起動する。出力デバイスを開けなければエラー
    pub fn start(cfg: Config, supplier: Supplier) -> Result<Engine, String> {
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let (ready_tx, ready_rx) = mpsc::channel();
        let st = status.clone();
        let thread = std::thread::Builder::new()
            .name("infinity-bgm engine".into())
            .spawn(move || run(cfg, supplier, rx, st, ready_tx))
            .map_err(|e| e.to_string())?;
        // ドライバによってはストリームを開く処理が戻ってこないことがある (その場合スレッドは残る)
        match ready_rx.recv_timeout(Duration::from_secs(15)) {
            Ok(Ok(())) => Ok(Engine {
                tx,
                status,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err("出力デバイスが応答しません".into()),
        }
    }

    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }

    /// 別スレッド (GUI) からコマンドを送るための送信口
    pub fn sender(&self) -> Sender<Command> {
        self.tx.clone()
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    /// 終了してスレッドを待つ
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        let _ = self.tx.send(Command::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// 出力デバイス名の一覧 (先頭に * が付いたものが既定)
pub fn list_devices() -> Result<Vec<String>, String> {
    let host = cpal::default_host();
    let def = host.default_output_device().map(|d| d.to_string());
    let devs = host.output_devices().map_err(|e| e.to_string())?;
    Ok(devs
        .map(|d| {
            let name = d.to_string();
            let mark = if Some(&name) == def.as_ref() {
                "*"
            } else {
                " "
            };
            format!("{mark} {name}")
        })
        .collect())
}

/// 譜面の既定の保存先 (OS 標準のユーザーデータ配下の infinity-bgm/scores)
pub fn default_save_dir() -> PathBuf {
    let env = |k| std::env::var_os(k).map(PathBuf::from);
    let home = env("HOME").unwrap_or_default();
    let base = if cfg!(windows) {
        env("APPDATA").unwrap_or(home)
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").unwrap_or(home.join(".local/share"))
    };
    base.join("infinity-bgm").join("scores")
}

// ---------------------------------------------------------------------------
// スレッド間の共有状態
// ---------------------------------------------------------------------------

struct Shared {
    volume: AtomicU32,
    paused: AtomicBool,
    underruns: AtomicU64,
    xruns: AtomicU64,
    stream_error: AtomicBool,
    /// 次の曲が必要になるまでの秒数 (f64 のビット)。ワーカーが全速にするか決める
    need_in: AtomicU64,
    quit: AtomicBool,
    render_ns: AtomicU64,
    /// レンダリング進捗 (0〜1 の f32 のビット)
    render_progress: AtomicU32,
}

enum FromWorker {
    Started(String),
    Saved(PathBuf),
    Done(Arc<Song>),
    Error(String),
}

// ---------------------------------------------------------------------------
// ワーカー (作曲 + レンダリング)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
fn lower_priority() {
    // QOS_CLASS_UTILITY: バックグラウンド処理向け。OBS やゲームに CPU を譲る
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(qos: u32, relative: i32) -> i32;
    }
    unsafe {
        pthread_set_qos_class_self_np(0x11, 0);
    }
}

#[cfg(not(target_os = "macos"))]
fn lower_priority() {
    // ponytail: Windows / Linux では優先度を下げていない (スロットリングだけ)。必要なら SetThreadPriority / nice を追加
}

struct Worker {
    supplier: Supplier,
    opts: Arc<Mutex<SupplyOptions>>,
    queue: Arc<Mutex<VecDeque<PathBuf>>>,
    save_dir: PathBuf,
    sh: Arc<Shared>,
    tx: Sender<FromWorker>,
    saved: u64,
}

impl Worker {
    fn run(mut self, jobs: Receiver<()>) {
        lower_priority();
        while jobs.recv().is_ok() {
            // 失敗したら 1 秒おいて次の譜面で再挑戦する
            loop {
                if self.sh.quit.load(Relaxed) {
                    return;
                }
                match self.next_song() {
                    Ok(Some(song)) => {
                        let _ = self.tx.send(FromWorker::Done(Arc::new(song)));
                        break;
                    }
                    Ok(None) => return,
                    Err(e) => {
                        let _ = self.tx.send(FromWorker::Error(e));
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        }
    }

    /// 次の譜面を取って保存し、レンダリングする (終了要求なら None)
    fn next_song(&mut self) -> Result<Option<Song>, String> {
        let queued = self.queue.lock().unwrap().pop_front();
        let score = match queued {
            Some(p) => load_score(&p)?,
            None => {
                let opts = self.opts.lock().unwrap().clone();
                (self.supplier)(&opts)?
            }
        };
        let _ = self.tx.send(FromWorker::Started(score.title.clone()));
        match self.save(&score) {
            Ok(p) => drop(self.tx.send(FromWorker::Saved(p))),
            Err(e) => drop(self.tx.send(FromWorker::Error(format!("譜面の保存: {e}")))),
        }
        let mut r = Renderer::new(&score).map_err(|e| format!("{}: {e}", score.title))?;
        let mut pcm = vec![0f32; r.total_frames() as usize * 2];
        let mut pos = 0;
        let mut busy_total = Duration::ZERO;
        while !r.is_done() {
            if self.sh.quit.load(Relaxed) {
                return Ok(None);
            }
            let t = Instant::now();
            let end = (pos + 8192 * 2).min(pcm.len());
            pos += r.render_block(&mut pcm[pos..end]) * 2;
            let busy = t.elapsed();
            busy_total += busy;
            self.sh.render_ns.fetch_add(busy.as_nanos() as u64, Relaxed);
            let p = r.progress() as f64;
            self.sh.render_progress.store((p as f32).to_bits(), Relaxed);
            // ここまでの速さから、残りを平常速度 (RENDER_DUTY) で作る時間を見積もる
            let rest = busy_total.as_secs_f64() / p * (1.0 - p) / RENDER_DUTY;
            let need_in = f64::from_bits(self.sh.need_in.load(Relaxed));
            if need_in > rest * URGENT_FACTOR + URGENT_MARGIN {
                std::thread::sleep(busy.mul_f64(1.0 / RENDER_DUTY - 1.0));
            }
        }
        Ok(Some(Song {
            title: score.title.clone(),
            genre: score.genre,
            meta: r.meta().clone(),
            pcm,
        }))
    }

    /// 日時 (UTC) + 連番 + タイトルのファイル名で YAML 保存する
    fn save(&mut self, score: &Score) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.save_dir).map_err(|e| e.to_string())?;
        let title: String = score
            .title
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .take(60)
            .collect();
        self.saved += 1;
        let path = self.save_dir.join(format!(
            "{}-{:03}_{title}.yaml",
            utc_stamp(SystemTime::now()),
            self.saved % 1000
        ));
        std::fs::write(&path, score.to_yaml()?).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }
}

fn load_score(p: &Path) -> Result<Score, String> {
    let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Score::from_yaml(&text).map_err(|e| format!("{}: {e}", p.display()))
}

/// "20261210-083015Z" 形式の UTC 日時
fn utc_stamp(t: SystemTime) -> String {
    let s = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let (days, sec) = (s.div_euclid(86400), s.rem_euclid(86400));
    // 1970-01-01 からの日数 → 年月日 (Howard Hinnant の civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}Z",
        sec / 3600,
        sec / 60 % 60,
        sec % 60
    )
}

// ---------------------------------------------------------------------------
// 出力 (cpal)
// ---------------------------------------------------------------------------

struct Output {
    /// None なら音を出さない (NULL_DEVICE)。cpal の Stream は Send でないことがあるのでこのスレッドで持つ
    stream: Option<cpal::Stream>,
    prod: rtrb::Producer<f32>,
    /// NULL_DEVICE のときはエンジン自身が読み捨てる
    sink: Option<rtrb::Consumer<f32>>,
    viz: rtrb::Consumer<f32>,
    name: String,
    rate: u32,
    resampler: Option<Resampler>,
}

fn open_output(name: Option<&str>, sh: &Arc<Shared>) -> Result<Output, String> {
    let ring = |rate: u32| rtrb::RingBuffer::<f32>::new((rate as f64 * RING_SECS) as usize * 2);
    if name == Some(NULL_DEVICE) {
        let (prod, cons) = ring(SAMPLE_RATE);
        let (_, viz) = rtrb::RingBuffer::new(2);
        return Ok(Output {
            stream: None,
            prod,
            sink: Some(cons),
            viz,
            name: NULL_DEVICE.into(),
            rate: SAMPLE_RATE,
            resampler: None,
        });
    }
    let host = cpal::default_host();
    let dev = match name {
        None => host.default_output_device(),
        Some(n) => {
            let devs: Vec<_> = host.output_devices().map_err(|e| e.to_string())?.collect();
            let lower = n.to_lowercase();
            let pos = devs.iter().position(|d| d.to_string() == n).or_else(|| {
                devs.iter()
                    .position(|d| d.to_string().to_lowercase().contains(&lower))
            });
            pos.map(|i| devs.into_iter().nth(i).unwrap())
        }
    }
    .ok_or_else(|| format!("出力デバイス {} が見つかりません", name.unwrap_or("(既定)")))?;
    let dev_name = dev.to_string();

    // 48 kHz / f32 を優先。無ければ f32 の既定レートで開き、簡易リサンプルする
    let ranges: Vec<_> = dev
        .supported_output_configs()
        .map_err(|e| format!("{dev_name}: {e}"))?
        .filter(|r| r.sample_format() == cpal::SampleFormat::F32)
        .collect();
    let config = ranges
        .iter()
        .find(|r| {
            r.channels() >= 2
                && r.min_sample_rate() <= SAMPLE_RATE
                && SAMPLE_RATE <= r.max_sample_rate()
        })
        .map(|r| r.with_sample_rate(SAMPLE_RATE))
        .or_else(|| {
            let def = dev.default_output_config().ok()?;
            (def.sample_format() == cpal::SampleFormat::F32).then_some(def)
        })
        .or_else(|| ranges.first().map(|r| r.with_max_sample_rate()))
        .ok_or_else(|| format!("{dev_name}: f32 出力に対応していません"))?;
    let mut config = config.config();
    config.buffer_size = cpal::BufferSize::Default;
    let (rate, ch) = (config.sample_rate, config.channels as usize);

    let (prod, mut cons) = ring(rate);
    let (mut viz_prod, viz) = rtrb::RingBuffer::new(rate as usize / 2 * 2);
    let sh2 = sh.clone();
    let sh3 = sh.clone();
    // 音量・一時停止のフェード (約 10 ms)
    let k = 1.0 - (-1.0 / (0.01 * rate as f32)).exp();
    let mut gain = 0f32;
    let mut started = false;
    let data_cb = move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
        // リアルタイムスレッド: 確保・ロック・I/O をしない
        let frames = data.len() / ch;
        let paused = sh2.paused.load(Relaxed);
        let target = if paused {
            0.0
        } else {
            f32::from_bits(sh2.volume.load(Relaxed))
        };
        let avail = cons.slots() / 2;
        if !paused && started && avail < frames {
            sh2.underruns.fetch_add(1, Relaxed);
        }
        let n = if paused && gain < 1e-4 {
            0
        } else {
            avail.min(frames)
        };
        data.fill(0.0);
        let Ok(chunk) = cons.read_chunk(n * 2) else {
            return;
        };
        let (a, b) = chunk.as_slices();
        let mut it = a.iter().chain(b);
        for f in data.chunks_mut(ch).take(n) {
            let (l, r) = (*it.next().unwrap(), *it.next().unwrap());
            gain += (target - gain) * k;
            let (l, r) = (l * gain, r * gain);
            if ch == 1 {
                f[0] = (l + r) * 0.5;
            } else {
                f[0] = l;
                f[1] = r;
            }
            let _ = viz_prod.push(l);
            let _ = viz_prod.push(r);
        }
        chunk.commit_all();
        started |= n > 0;
    };
    let err_cb = move |e: cpal::Error| match e.kind() {
        // 既定デバイスの切り替えに追従した (作り直し不要)
        cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::RealtimeDenied => {}
        cpal::ErrorKind::Xrun => {
            sh3.xruns.fetch_add(1, Relaxed);
        }
        _ => sh3.stream_error.store(true, Relaxed),
    };
    let stream = dev
        .build_output_stream::<f32, _, _>(config, data_cb, err_cb, Some(Duration::from_secs(5)))
        .map_err(|e| format!("{dev_name}: {e}"))?;
    stream.play().map_err(|e| format!("{dev_name}: {e}"))?;
    Ok(Output {
        stream: Some(stream),
        prod,
        sink: None,
        viz,
        name: dev_name,
        rate,
        resampler: (rate != SAMPLE_RATE).then(|| Resampler::new(rate)),
    })
}

/// 48 kHz → デバイスのレートへの線形補間リサンプラ
// ponytail: 線形補間なので折り返し・高域減衰が少しある。気になればポリフェーズ FIR に
struct Resampler {
    step: f64,
    pos: f64,
    prev: [f32; 2],
}

impl Resampler {
    fn new(rate: u32) -> Resampler {
        Resampler {
            step: SAMPLE_RATE as f64 / rate as f64,
            pos: 0.0,
            prev: [0.0; 2],
        }
    }

    fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let n = input.len() / 2;
        let get = |i: isize, c: usize| {
            if i < 0 {
                self.prev[c]
            } else {
                input[i as usize * 2 + c]
            }
        };
        // pos は入力ブロック内の位置 (-1 = 前のブロックの最後のフレーム)
        while self.pos < (n - 1) as f64 {
            let i = self.pos.floor();
            let t = (self.pos - i) as f32;
            for c in 0..2 {
                let (a, b) = (get(i as isize, c), get(i as isize + 1, c));
                out.push(a + (b - a) * t);
            }
            self.pos += self.step;
        }
        self.pos -= n as f64;
        self.prev = [input[(n - 1) * 2], input[(n - 1) * 2 + 1]];
    }
}

// ---------------------------------------------------------------------------
// メーターと可視化
// ---------------------------------------------------------------------------

struct Meter {
    peak: [f32; 2],
    sum: [f64; 2],
    n: usize,
    /// 直近 1024 フレームの L+R (循環)
    hist: Vec<f32>,
    w: usize,
}

impl Meter {
    fn new() -> Meter {
        Meter {
            peak: [0.0; 2],
            sum: [0.0; 2],
            n: 0,
            hist: vec![0.0; 1024],
            w: 0,
        }
    }

    fn feed(&mut self, l: f32, r: f32) {
        for (c, x) in [l, r].into_iter().enumerate() {
            self.peak[c] = self.peak[c].max(x.abs());
            self.sum[c] += (x * x) as f64;
        }
        self.n += 1;
        self.hist[self.w] = (l + r) * 0.5;
        self.w = (self.w + 1) % self.hist.len();
    }

    /// (peak, rms) を返してリセットする
    fn take(&mut self) -> ([f32; 2], [f32; 2]) {
        let n = self.n.max(1) as f64;
        let rms = self.sum.map(|s| (s / n).sqrt() as f32);
        let peak = self.peak;
        (self.peak, self.sum, self.n) = ([0.0; 2], [0.0; 2], 0);
        (peak, rms)
    }

    fn viz(&self, rate: u32) -> Viz {
        let len = self.hist.len();
        let x: Vec<f32> = (0..len).map(|i| self.hist[(self.w + i) % len]).collect();
        // 波形: 4 サンプルごとに絶対値が最大のもの
        let wave = x
            .chunks(4)
            .map(|c| {
                c.iter()
                    .fold(0f32, |m, &v| if v.abs() > m.abs() { v } else { m })
            })
            .collect();
        // スペクトラム: ハン窓 + 1024 点 FFT → 対数 32 帯域
        let mut re: Vec<f32> = x
            .iter()
            .enumerate()
            .map(|(i, v)| v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / len as f32).cos()))
            .collect();
        let mut im = vec![0f32; len];
        fft(&mut re, &mut im);
        let bin_hz = rate as f32 / len as f32;
        let edges: Vec<f32> = (0..=32)
            .map(|i| 40.0 * 500f32.powf(i as f32 / 32.0))
            .collect();
        let spectrum = edges
            .windows(2)
            .map(|e| {
                let (a, b) = ((e[0] / bin_hz) as usize, ((e[1] / bin_hz) as usize).max(1));
                let p = (a..b.max(a + 1).min(len / 2))
                    .map(|k| re[k] * re[k] + im[k] * im[k])
                    .fold(0f32, f32::max);
                // 窓の利得 (0.5) と片側スペクトラムで正弦波の振幅に換算
                10.0 * (p.max(1e-12) * (4.0 / len as f32).powi(2)).log10()
            })
            .collect();
        Viz { wave, spectrum }
    }
}

/// インプレースの基数 2 FFT (長さは 2 の冪)
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wi, wr) = (ang * k as f32).sin_cos();
                let (a, b) = (s + k, s + k + len / 2);
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

// ---------------------------------------------------------------------------
// エンジンスレッド
// ---------------------------------------------------------------------------

fn track_status(song: &Song, frame: f64) -> TrackStatus {
    let m = &song.meta;
    let f = frame.max(0.0) as u64;
    let key = m.key_at(f);
    TrackStatus {
        title: song.title.clone(),
        genre: song.genre,
        bpm: m.bpm_at(f),
        key: format!("{} {}", key.root, format!("{:?}", key.scale).to_lowercase()),
        length: song.secs(),
        position: frame.max(0.0) / SAMPLE_RATE as f64,
        section: m
            .sections
            .iter()
            .find(|s| s.start <= f && f < s.end)
            .map(|s| {
                if s.name.is_empty() {
                    format!("{:?}", s.kind).to_lowercase()
                } else {
                    s.name.clone()
                }
            }),
        bar: m.bar_at(f),
    }
}

fn run(
    cfg: Config,
    supplier: Supplier,
    rx: Receiver<Command>,
    status: Arc<Mutex<Status>>,
    ready: Sender<Result<(), String>>,
) {
    let sh = Arc::new(Shared {
        volume: AtomicU32::new(cfg.volume.clamp(0.0, 1.0).to_bits()),
        paused: AtomicBool::new(false),
        underruns: AtomicU64::new(0),
        xruns: AtomicU64::new(0),
        stream_error: AtomicBool::new(false),
        need_in: AtomicU64::new(0),
        quit: AtomicBool::new(false),
        render_ns: AtomicU64::new(0),
        render_progress: AtomicU32::new(0),
    });
    let mut device = cfg.device.clone();
    let mut out = match open_output(device.as_deref(), &sh) {
        Ok(o) => Some(o),
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    if let Some(o) = &out {
        let mut st = status.lock().unwrap();
        (st.device, st.sample_rate) = (o.name.clone(), o.rate);
    }
    let _ = ready.send(Ok(()));

    // ワーカー
    let opts = Arc::new(Mutex::new(SupplyOptions::default()));
    let queue = Arc::new(Mutex::new(VecDeque::new()));
    let (job_tx, job_rx) = mpsc::channel();
    let (wtx, wrx) = mpsc::channel();
    let worker = Worker {
        supplier,
        opts: opts.clone(),
        queue: queue.clone(),
        save_dir: cfg.save_dir.clone().unwrap_or_else(default_save_dir),
        sh: sh.clone(),
        tx: wtx,
        saved: 0,
    };
    let worker = std::thread::Builder::new()
        .name("infinity-bgm render".into())
        .spawn(move || worker.run(job_rx))
        .expect("ワーカースレッドを起動できません");

    let mut dj = Dj::new(cfg.seed);
    dj.set_transition(cfg.transition);
    let mut requested = false;
    let mut viz_on = false;
    let mut meter = Meter::new();
    let mut buf = vec![0f32; CHUNK * 2];
    let mut res_buf = Vec::with_capacity(CHUNK * 4);
    let (mut last_status, mut last_cpu) = (Instant::now(), Instant::now());
    let (mut mix_ns, mut render_ns_prev) = (0u64, 0u64);
    let (mut render_cpu, mut mixer_cpu) = (0f32, 0f32);
    let mut retry_at: Option<Instant> = None;
    let mut st = Status::default();

    loop {
        // コマンド
        while let Ok(c) = rx.try_recv() {
            match c {
                Command::SetPaused(p) => sh.paused.store(p, Relaxed),
                Command::Skip => dj.skip(),
                Command::SetVolume(v) => sh.volume.store(v.clamp(0.0, 1.0).to_bits(), Relaxed),
                Command::SetTransition(k) => dj.set_transition(k),
                Command::Enqueue(p) => queue.lock().unwrap().push_back(p),
                Command::SetDevice(d) => {
                    device = d;
                    out = None;
                    retry_at = Some(Instant::now());
                }
                Command::SetVisualizer(on) => viz_on = on,
                Command::SetSupply(o) => *opts.lock().unwrap() = o,
                Command::Quit => {
                    sh.quit.store(true, Relaxed);
                    drop(job_tx);
                    drop(out);
                    let _ = worker.join();
                    return;
                }
            }
        }

        // ワーカーからの結果
        while let Ok(m) = wrx.try_recv() {
            match m {
                FromWorker::Started(t) => st.rendering = Some((t, 0.0)),
                FromWorker::Saved(p) => st.saved = Some(p),
                FromWorker::Done(song) => {
                    dj.push(song);
                    requested = false;
                    st.rendering = None;
                }
                FromWorker::Error(e) => st.error = Some(e),
            }
        }
        if dj.needs_next() && !requested {
            requested = job_tx.send(()).is_ok();
        }
        let null = out.as_ref().is_some_and(|o| o.stream.is_none());
        let need_in = if null { 0.0 } else { dj.secs_until_needed() };
        sh.need_in.store(need_in.to_bits(), Relaxed);

        // ストリームの異常 (切断など) → 作り直す
        if sh.stream_error.swap(false, Relaxed) {
            st.error = Some("出力ストリームのエラー。開き直します".into());
            out = None;
            retry_at = Some(Instant::now());
        }
        if out.is_none() && retry_at.is_some_and(|t| Instant::now() >= t) {
            // 指定のデバイスが開けなければ OS の既定デバイスで続ける (配信を止めないため)
            let opened = match open_output(device.as_deref(), &sh) {
                Err(e) if device.is_some() => open_output(None, &sh)
                    .inspect(|o| {
                        st.error = Some(format!("{e}。既定のデバイス {} で再生します", o.name));
                    })
                    .map_err(|e2| format!("{e} / {e2}")),
                r => r,
            };
            match opened {
                Ok(o) => {
                    out = Some(o);
                    retry_at = None;
                }
                Err(e) => {
                    st.error = Some(e);
                    retry_at = Some(Instant::now() + Duration::from_secs(2));
                }
            }
        }

        // ミキサー: リングバッファに空きがある限り先行して書く
        let mut idle = true;
        if let Some(o) = &mut out
            && dj.now_playing().is_some()
        {
            let need = (CHUNK as f64 * o.rate as f64 / SAMPLE_RATE as f64) as usize * 2 + 8;
            // 音を出さない出力では実時間より速く回すが、次の曲が届くまでは待つ (ループ延長にしない)。
            // コマンドやワーカーの結果も見たいので 1 回に回す量を区切る
            let wait = |dj: &Dj| null && requested && dj.secs_until_needed() < 1.0;
            let mut budget = if null { 64 } else { usize::MAX };
            while o.prod.slots() >= need && budget > 0 && !wait(&dj) {
                budget -= 1;
                let t = Instant::now();
                dj.process(&mut buf);
                let data = match &mut o.resampler {
                    Some(r) => {
                        res_buf.clear();
                        r.process(&buf, &mut res_buf);
                        &res_buf[..]
                    }
                    None => &buf[..],
                };
                let _ = o.prod.push_partial_slice(data);
                mix_ns += t.elapsed().as_nanos() as u64;
                idle = false;
                if let Some(sink) = &mut o.sink {
                    // 音を出さない出力: 読み捨ててメーターにだけ通す
                    if let Ok(c) = sink.read_chunk(sink.slots()) {
                        let (a, b) = c.as_slices();
                        for f in a.as_chunks::<2>().0.iter().chain(b.as_chunks::<2>().0) {
                            meter.feed(f[0], f[1]);
                        }
                        c.commit_all();
                    }
                }
            }
            // 実際に再生された音 (音量適用後) でメーター
            if let Ok(c) = o.viz.read_chunk(o.viz.slots() & !1) {
                let (a, b) = c.as_slices();
                for f in a.as_chunks::<2>().0.iter().chain(b.as_chunks::<2>().0) {
                    meter.feed(f[0], f[1]);
                }
                c.commit_all();
            }
        }

        // 状態の更新
        let now = Instant::now();
        if now - last_status >= STATUS_EVERY {
            last_status = now;
            if now - last_cpu >= Duration::from_secs(1) {
                let wall = (now - last_cpu).as_nanos() as f32;
                let r = sh.render_ns.load(Relaxed);
                render_cpu = (r - render_ns_prev) as f32 / wall;
                mixer_cpu = mix_ns as f32 / wall;
                (render_ns_prev, mix_ns, last_cpu) = (r, 0, now);
            }
            let (peak, rms) = meter.take();
            let (rate, latency) = out.as_ref().map_or((0, 0.0), |o| {
                let filled = o.prod.buffer().capacity() - o.prod.slots();
                (o.rate, filled as f64 / 2.0 / o.rate as f64)
            });
            let lat = latency * SAMPLE_RATE as f64;
            st.paused = sh.paused.load(Relaxed);
            st.volume = f32::from_bits(sh.volume.load(Relaxed));
            st.device = out.as_ref().map_or(String::new(), |o| o.name.clone());
            st.sample_rate = rate;
            st.current = dj.now_playing().map(|(s, f)| track_status(s, f - lat));
            st.next = dj
                .upcoming()
                .map(|(s, f)| track_status(s, f.map_or(0.0, |f| f - lat)));
            if let Some(r) = &mut st.rendering {
                r.1 = f32::from_bits(sh.render_progress.load(Relaxed));
            }
            st.transition = dj.transition_info();
            st.forced_transition = dj.forced_transition();
            st.transitions = dj.completed();
            st.peak = peak;
            st.rms = rms;
            st.viz = viz_on.then(|| meter.viz(rate.max(1)));
            st.underruns = sh.underruns.load(Relaxed);
            st.xruns = sh.xruns.load(Relaxed);
            st.render_cpu = render_cpu;
            st.mixer_cpu = mixer_cpu;
            st.queued = queue.lock().unwrap().len();
            *status.lock().unwrap() = st.clone();
        }

        if !(null && !idle) {
            std::thread::sleep(Duration::from_millis(if null { 1 } else { 5 }));
        }
    }
}

/// 時刻から作るシード (シード省略時用)
pub fn time_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 音を出さない出力でエンジン全体 (ワーカー・保存・キュー・コマンド・状態) を回す
    #[test]
    fn engine_runs_headless() {
        let dir = std::env::temp_dir().join(format!("infinity-bgm-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sunset = Score::from_yaml(include_str!("../examples/sunset_drive.yaml")).unwrap();
        let cfg = Config {
            device: Some(NULL_DEVICE.into()),
            save_dir: Some(dir.clone()),
            ..Config::default()
        };
        let e = Engine::start(cfg, Box::new(move |_| Ok(sunset.clone()))).unwrap();
        e.send(Command::Enqueue(
            concat!(env!("CARGO_MANIFEST_DIR"), "/examples/neon_highway.yaml").into(),
        ));
        e.send(Command::SetVisualizer(true));
        e.send(Command::SetTransition(Some(TransitionKind::EchoOut)));
        let t0 = Instant::now();
        let st = loop {
            let st = e.status();
            if st.transitions >= 2 {
                break st;
            }
            assert!(t0.elapsed() < Duration::from_secs(120), "{st:?}");
            std::thread::sleep(Duration::from_millis(20));
        };
        e.shutdown();
        assert_eq!(st.device, NULL_DEVICE);
        assert_eq!(st.forced_transition, Some(TransitionKind::EchoOut));
        assert!(st.current.is_some() && st.error.is_none(), "{st:?}");
        let v = st.viz.unwrap();
        assert_eq!((v.wave.len(), v.spectrum.len()), (256, 32));
        // キューの譜面は 1 回だけ使われ、あとは供給関数の曲。全部保存されている
        let saved: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        let count = |t: &str| saved.iter().filter(|f| f.ends_with(t)).count();
        assert_eq!(count("_Neon_Highway.yaml"), 1, "{saved:?}");
        assert!(count("_Sunset_Drive.yaml") >= 2, "{saved:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn utc_stamp_formats_civil_date() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_891_415); // 2026-12-10 08:30:15 UTC
        assert_eq!(utc_stamp(t), "20261210-083015Z");
        assert_eq!(utc_stamp(SystemTime::UNIX_EPOCH), "19700101-000000Z");
    }

    #[test]
    fn resampler_keeps_length_and_shape() {
        // 48 kHz の 1 kHz 正弦波を 44.1 kHz に変換して、長さと振幅を確かめる
        let mut r = Resampler::new(44_100);
        let mut out = vec![];
        for blk in 0..10 {
            let input: Vec<f32> = (0..CHUNK * 2)
                .map(|i| {
                    let n = (blk * CHUNK + i / 2) as f32;
                    (std::f32::consts::TAU * 1000.0 * n / 48_000.0).sin()
                })
                .collect();
            r.process(&input, &mut out);
        }
        let expect = 10 * CHUNK * 44_100 / 48_000;
        assert!(
            (out.len() / 2).abs_diff(expect) <= 2,
            "{} {expect}",
            out.len() / 2
        );
        let peak = out.iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!((0.97..=1.0).contains(&peak), "{peak}");
    }

    #[test]
    fn fft_finds_sine() {
        let mut m = Meter::new();
        for i in 0..1024 {
            let x = 0.5 * (std::f32::consts::TAU * 1000.0 * i as f32 / 48_000.0).sin();
            m.feed(x, x);
        }
        let v = m.viz(48_000);
        let (band, db) = v
            .spectrum
            .iter()
            .enumerate()
            .fold((0, -999f32), |b, (i, &d)| if d > b.1 { (i, d) } else { b });
        // 1 kHz は 40 Hz × 500^(i/32) の帯域 16 付近、振幅 0.5 ≒ -6 dBFS
        assert!((15..=17).contains(&band), "{band}");
        assert!((-9.0..=-4.0).contains(&db), "{db}");
        assert_eq!(v.wave.len(), 256);
    }
}
