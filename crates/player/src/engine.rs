//! 再生エンジン: 作曲 / レンダリング → DJ ミキサー → リングバッファ → cpal 出力。
//!
//! スレッド構成:
//! - **ワーカー**: 供給関数 (作曲) から次の曲の譜面を受け取って保存し、スロットリングしながら
//!   レンダリングする。次の曲が必要になる時刻 (最も早いトランジションの開始) に余裕を持って間に合う
//!   ペースに CPU 割合を調整する (下限 15%)。優先度は [`Config::priority`] ([`set_thread_priority`])
//! - **エンジン (ミキサー)**: コマンド処理、[`Dj`] で最終 PCM を作ってリングバッファへ先行書き込み、
//!   メーター・可視化・状態スナップショットの更新、ストリームの (再) オープン
//! - **cpal のコールバック**: リングバッファから読んで音量を掛けるだけ (確保・ロック・I/O なし)
//! - **UI**: [`Engine::send`] でコマンドを送り、[`Engine::status`] でスナップショットを取る
//!
//! 保持する PCM は「再生中の曲 + 次の曲」の 2 曲分と、トランジション後に作り始める 3 曲目だけ。

use crate::dj::{DeckView, Dj, Song, TempoMode, TransitionInfo, TransitionKind, TransitionRecord};
use crate::render::{Renderer, SAMPLE_RATE};
use crate::score::{GenreId, Score};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// 音を出さずに実時間より速く回す出力 (長時間の安定性確認用)
pub const NULL_DEVICE: &str = "null";
/// ワーカーが使う CPU の割合 (1 コアに対して) の下限。間に合うならこの速さで作る
const RENDER_DUTY: f64 = 0.15;
/// 次の曲は「必要になる時刻 − READY_MARGIN 秒」までの残り時間を READY_SAFETY で割った時間で作り終える
/// ペースにする (ここまでの実測の速さから毎ブロック計算し直す。遅いコアに回されても追従する)
const READY_MARGIN: f64 = 15.0;
const READY_SAFETY: f64 = 1.5;
/// リングバッファの長さ (秒)
const RING_SECS: f64 = 0.3;
/// ミキサーが 1 回に作るフレーム数 (48 kHz)
const CHUNK: usize = 1024;
/// 波形をつかんでいる間に先行して書く長さの上限 (秒)。手の動きが聞こえるまでの遅れを縮める
/// (通常は RING_SECS まで先行する)
const SCRUB_LEAD: f64 = 0.05;
/// つかんだ瞬間に、先行して書いてあった音を捨てる前のフェードアウトの長さ (秒)
const FLUSH_FADE: f32 = 0.003;
/// 表示の遅れの微調整 ([`Config::display_offset`]) の範囲 (秒)
pub const MAX_DISPLAY_OFFSET: f64 = 1.0;
/// 波形表示用に残すミキサーのブロックの記録の数 (CHUNK ごと。約 2.7 秒分。遅延 + 微調整より長く)
const HIST_LEN: usize = 128;
/// 状態の更新間隔
const STATUS_EVERY: Duration = Duration::from_millis(50);
/// デバイスへの問い合わせ (出力に対応しているか・名前・既定のデバイス) を待つ上限。
/// 仮想デバイス (macOS の Steam Streaming Speakers など) はドライバの中で返ってこないことがある。
/// 正常なデバイスは数 ms で返るので、これを超えたら「応答なし」として一覧から外す
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// 出力を開く処理全体 (デバイスの検索 + 設定の問い合わせ + ストリームの作成・開始) を待つ上限。
/// Bluetooth の機器の起こしなどで数秒かかることがあるので PROBE_TIMEOUT より長め
const OPEN_TIMEOUT: Duration = if cfg!(test) {
    Duration::from_secs(1)
} else {
    Duration::from_secs(8)
};

// ---------------------------------------------------------------------------
// 公開 API
// ---------------------------------------------------------------------------

/// UI → エンジンのコマンド
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// 一時停止 (true) / 再生 (false)。10 ms でフェードする。完全停止 ([`Command::Stop`]) 中の再生は、
    /// 次の曲の作曲 (キューがあればそこ) から始め直す (曲が届くまで出力は無音のまま)
    SetPaused(bool),
    /// 次の曲 (B) を捨てて作曲し直す (作曲・レンダリング中なら中断して捨てる)。ジャンル・明るさの設定に従って
    /// 通常の次の曲の選び方をもう一度引く。つなぎの最中・B がキューの譜面のとき・完全停止中は無視する
    Regenerate,
    /// 完全停止: 出力を無音にし (先行して書いた音は約 3 ms で消して捨てる)、両デッキを空にし、作曲・レンダリング中の
    /// 次の曲を中断して捨てる。キューに積んだ譜面は残す。停止中は作曲もレンダリングもしない
    Stop,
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
    /// 可視化データ (デッキの波形表示用の位置) を作るか
    SetVisualizer(bool),
    /// 供給関数に渡す設定
    SetSupply(SupplyOptions),
    /// 再生中の曲の波形をつかむ (通常再生を止め、以後は [`Command::ScrubBy`] の位置へ可変速で追従する)。
    /// トランジション中・スキップの予定があるときは無視する
    Grab,
    /// つかんだ位置を動かす (曲のフレーム、負 = 巻き戻し)。曲頭〜次の繋ぎの少し手前に収める
    ScrubBy(f64),
    /// 離す (その位置から通常再生に戻る)
    Release,
    /// 再生中の曲のこの位置 (曲のフレーム) へ一気に飛ぶ (約 30 ms のクロスフェード)。曲頭〜次の繋ぎの少し手前に
    /// 収める。トランジション中・スキップの予定があるときは無視する ([`Dj::seek_to`](crate::dj::Dj::seek_to))
    SeekTo(f64),
    /// 表示 (波形・再生位置) を出力の遅延の見積もりよりさらに遅らせる秒数 (負なら早める)。[`Config::display_offset`]
    SetDisplayOffset(f64),
    Quit,
}

/// 供給関数 (作曲) に渡す共有設定
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SupplyOptions {
    /// 有効なジャンル (空なら全部)
    pub genres: Vec<GenreId>,
    /// 直前に用意した曲 (次の曲はこの曲と重なる)。ワーカーが曲を取るたびに入れる (キュー・スキップでも実際に
    /// 前に鳴る曲になる)
    pub after: Option<crate::compose::After>,
    /// 明るさの設定 (-2〜2、None = おまかせ。[`crate::compose::Options::mood`])。変えると次に作曲する曲から効く
    pub mood: Option<i8>,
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
    /// 再生テンポの倍率 (音程を保つ伸縮) の決め方 ([`Dj::tempo`])
    pub tempo: TempoMode,
    pub volume: f32,
    /// トランジション選択の乱数シード
    pub seed: u64,
    /// ワーカー (作曲 + レンダリング) の優先度。描画の手伝いのスレッドも同じ優先度にする
    pub priority: Priority,
    /// 1 曲の描画に使うスレッド数 (ワーカーを含む。[`Renderer::set_threads`])
    pub render_threads: usize,
    /// 供給関数に渡す設定の初期値 (以後は [`Command::SetSupply`] で変える)
    pub supply: SupplyOptions,
    /// 表示の遅れの微調整 (秒)。表示の位置は、出力の遅延の見積もり (リングバッファ + cpal が報告する
    /// デバイス側の遅延) にこれを足しただけ遅らせる。見積もりに入らない遅延 (Bluetooth、仮想デバイス、
    /// 配信ソフトの仮想ケーブルなど) を合わせる用。音を出さない出力では使わない (遅延 0)
    pub display_offset: f64,
    /// 最初の曲をこの位置 (秒、曲の時間) を含む小節の頭から、フェードインで始める (前回の続きから再開する用)
    pub resume_at: Option<f64>,
    /// 出力デバイスを開くのを待たずに始める。開けない間は曲を進めず、開けるまで試し続ける (GUI)。
    /// false なら、開けないときは [`Engine::start`] がエラーを返す
    pub retry_output: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            device: None,
            save_dir: None,
            transition: None,
            tempo: TempoMode::Auto,
            volume: 0.8,
            seed: 1,
            priority: Priority::default(),
            render_threads: crate::render::default_threads(),
            supply: SupplyOptions::default(),
            display_offset: 0.0,
            resume_at: None,
            retry_output: false,
        }
    }
}

/// 曲のエラー (次の曲で再挑戦するもの) を出しておく時間
const NOTICE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 30 });

/// 再開のフェードインの長さ (秒)
const RESUME_FADE: f64 = 1.0;

/// `frame` を含む小節の頭 (曲のフレーム)。`bars` は小節の頭の昇順
pub fn bar_floor(bars: &[u64], frame: f64) -> f64 {
    bars.iter()
        .rev()
        .find(|&&b| b as f64 <= frame)
        .map_or(0.0, |&b| b as f64)
}

/// 状態のスナップショット (約 20 回 / 秒で更新)
#[derive(Debug, Clone, Default)]
pub struct Status {
    pub paused: bool,
    /// 完全停止中 ([`Command::Stop`])。再生を押すと false に戻る (曲が届くまでは `current` が無い)
    pub stopped: bool,
    /// 次の曲 (B、レンダリング中を含む) がキューの譜面 ([`Command::Regenerate`] で作り直さない)
    pub next_queued: bool,
    pub volume: f32,
    pub device: String,
    pub sample_rate: u32,
    /// 出力のバッファのサイズ (フレーム)。None = 既定 (OS 任せ)・音を出さない出力
    pub buffer: Option<u32>,
    pub current: Option<TrackStatus>,
    pub next: Option<TrackStatus>,
    /// レンダリング中の曲 (タイトル, ジャンル, 進捗 0〜1)。作曲 (譜面) ができた時点で入る
    pub rendering: Option<(String, GenreId, f32)>,
    /// 進行中または予定のトランジション
    pub transition: Option<TransitionInfo>,
    /// スキップを受け付けて、次の曲のレンダリングを待っている (届き次第、次の小節頭から繋ぐ)
    pub skip_waiting: bool,
    /// 外から指定している種類 (None = 自動)
    pub forced_transition: Option<TransitionKind>,
    /// 完了したトランジションの数と、最後のトランジション
    pub transitions: u64,
    pub last_transition: Option<TransitionRecord>,
    /// 最後に届いた曲: 作曲開始から届くまでの秒数と、届いた時点で次の曲が必要になるまでの残り秒数
    /// (0 = 間に合わずループで待っていた)
    pub render_secs: f64,
    pub render_lead: f64,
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
    /// いまのエラー (供給・レンダリング・デバイス)。出力のエラーは開けたら消え、曲のエラーと既定のデバイスに替えた知らせは
    /// [`NOTICE`] で消える
    pub error: Option<String>,
    /// 出力の遅延の見積もり (秒): (リングバッファに溜まっている分, デバイス側 = cpal が最後に受け取った
    /// コールバックのバッファの残り + その先頭が鳴るまでの時間 (playback − callback))。
    /// 表示の位置は、この和に表示の遅れの微調整を足しただけ遅らせる
    pub latency: (f64, f64),
    /// cpal のコールバック 1 回のフレーム数と、その先頭が鳴るまでの時間 (秒、playback − callback)
    pub callback: (u32, f64),
    /// 表示の遅れの微調整 (秒、[`Config::display_offset`])
    pub display_offset: f64,
    /// 波形をつかんで動かせる位置の上限 (再生中の曲のフレーム、[`Dj::scrub_limit`])
    pub scrub_limit: f64,
    /// 波形をつかんでいる (離して 1 倍速へ戻している途中を含む)
    pub scrubbing: bool,
    /// 再生中の曲の譜面を保存したファイル (再開用。保存できなかった曲は None)
    pub current_score: Option<PathBuf>,
    /// 供給の設定 (有効なジャンル・明るさ。[`Command::SetSupply`] の最後の値)
    pub genres: Vec<GenreId>,
    pub mood: Option<i8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackStatus {
    pub title: String,
    pub genre: GenreId,
    /// 実際のテンポ (曲本来のテンポ × [`speed`](Self::speed))
    pub bpm: f64,
    /// 再生速度の倍率 (伸縮・重ねる繋ぎの可変速を含む。1 = 曲本来のテンポ)
    pub speed: f64,
    /// 例 "A minor"
    pub key: String,
    /// 長さと現在位置 (秒)。位置は出力の遅延の見積もり ([`Status::latency`]) を差し引いた、聞こえている位置
    pub length: f64,
    pub position: f64,
    /// 現在のセクション (名前があれば名前、無ければ種類)
    pub section: Option<String>,
    /// 現在の小節 (1 始まり)
    pub bar: u32,
    /// 明るさ (譜面に書いてあれば。作曲時の設定とスコア)
    pub mood: Option<crate::score::MoodInfo>,
}

/// 波形表示用のデッキの状態 (Status と一緒に約 20 Hz で更新。波形データは Arc で共有)
#[derive(Debug, Clone)]
pub struct Viz {
    /// 位置がいつの時点のものか。表示側は「位置 + 経過時間 × 速度」で補間できる
    pub at: Instant,
    /// デッキ A (再生中) / B (次の曲)。位置は出力の遅延の見積もり ([`Status::latency`]) を差し引いた、聞こえている位置
    pub decks: [Option<DeckView>; 2],
}

/// 再生エンジン。drop すると終了する
pub struct Engine {
    tx: Sender<Command>,
    status: Arc<Mutex<Status>>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// スレッドを起動する。出力デバイスを開けなければエラー ([`Config::retry_output`] なら開けなくても始める)
    pub fn start(cfg: Config, supplier: Supplier) -> Result<Engine, String> {
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let (ready_tx, ready_rx) = mpsc::channel();
        let st = status.clone();
        let thread = std::thread::Builder::new()
            .name("infinity-bgm engine".into())
            .spawn(move || run(cfg, supplier, rx, st, ready_tx))
            .map_err(|e| e.to_string())?;
        // 出力を開く処理は OPEN_TIMEOUT で諦める (open_output) ので、ここは念のための上限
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

/// 出力デバイス名の一覧 (先頭に * が付いたものが既定)。応答しないデバイスは含めない
pub fn list_devices() -> Result<Vec<String>, String> {
    let (devs, def) = output_devices()?;
    Ok(devs
        .into_iter()
        .map(|(_, name)| {
            let mark = if Some(&name) == def.as_ref() {
                "*"
            } else {
                " "
            };
            format!("{mark} {name}")
        })
        .collect())
}

type Job<R> = Box<dyn FnOnce() -> R + Send>;

/// 固まりうる処理を 1 件ずつ別スレッドで並行に実行し、`timeout` までに返った結果を返す (返らなければ None)。
/// 全件が返った時点で戻るので、正常なものだけなら待ち時間は増えない。
/// 返らなかったスレッドは止める手段が無いので放置する (join しない。Rust のスレッドはプロセスの終了を妨げない)
// ponytail: 固まったスレッドは問い合わせのたびに 1 本ずつ残る。気になればデバイスごとに結果を覚える
fn run_with_timeout<R: Send + 'static>(jobs: Vec<Job<R>>, timeout: Duration) -> Vec<Option<R>> {
    let deadline = Instant::now() + timeout;
    let (tx, rx) = mpsc::channel();
    let mut out: Vec<Option<R>> = jobs.iter().map(|_| None).collect();
    for (i, job) in jobs.into_iter().enumerate() {
        let tx = tx.clone();
        let _ = std::thread::Builder::new()
            .name("infinity-bgm device probe".into())
            .spawn(move || {
                let _ = tx.send((i, job()));
            });
    }
    drop(tx);
    for _ in 0..out.len() {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok((i, r)) => out[i] = Some(r),
            Err(_) => break,
        }
    }
    out
}

/// 応答した出力デバイスと名前、既定のデバイスの名前。
/// `host.output_devices()` は全デバイスに設定を問い合わせる (そこで固まりうる) ので使わず、
/// `devices()` (ID の列挙だけ) からデバイスごとに PROBE_TIMEOUT 付きで問い合わせる
type Devices = (Vec<(cpal::Device, String)>, Option<String>);
fn output_devices() -> Result<Devices, String> {
    let host = cpal::default_host();
    let devs = host.devices().map_err(|e| e.to_string())?;
    // (出力デバイス (既定の問い合わせでは None), 名前)。出力に対応しないデバイスは None
    type Probe = Option<(Option<cpal::Device>, String)>;
    let mut jobs: Vec<Job<Probe>> = vec![Box::new(|| {
        let d = cpal::default_host().default_output_device()?;
        Some((None, d.to_string()))
    })];
    for d in devs {
        jobs.push(Box::new(move || {
            let name = d.to_string();
            d.supports_output().then_some((Some(d), name))
        }));
    }
    let mut res = run_with_timeout(jobs, PROBE_TIMEOUT).into_iter();
    let def = res.next().flatten().flatten().map(|(_, n)| n);
    let (mut list, mut hung) = (vec![], 0);
    for r in res {
        match r {
            None => hung += 1,
            Some(Some((Some(d), n))) => list.push((d, n)),
            Some(_) => {}
        }
    }
    if hung > 0 {
        eprintln!("応答しないオーディオデバイスを {hung} 件除外しました");
    }
    Ok((list, def))
}

/// 譜面の既定の保存先: 起動時のカレントディレクトリの `scores`。
/// カレントディレクトリが取れなければ警告して、以前の既定 ([`data_save_dir`]) に保存する
pub fn default_save_dir() -> PathBuf {
    let cwd = std::env::current_dir();
    if let Err(e) = &cwd {
        eprintln!(
            "カレントディレクトリを取得できません ({e})。譜面は {} に保存します",
            data_save_dir().display()
        );
    }
    save_dir_in(cwd.ok())
}

fn save_dir_in(cwd: Option<PathBuf>) -> PathBuf {
    cwd.map_or_else(data_save_dir, |d| d.join("scores"))
}

/// OS 標準のユーザーデータ配下の infinity-bgm/scores (以前の版の既定の保存先)
fn data_save_dir() -> PathBuf {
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
    /// 先行して書いてある音を捨てる (波形をつかんだ瞬間。コールバックがフェードアウトしてから捨てる)
    flush: AtomicBool,
    /// 次の曲が必要になるまでの秒数 (f64 のビット)。ワーカーが全速にするか決める
    need_in: AtomicU64,
    quit: AtomicBool,
    /// 完全停止・次の曲の作り直しの回数。ワーカーは依頼を受けたときの値と違えば、作っている曲を捨てる
    cancels: AtomicU64,
    render_ns: AtomicU64,
    /// レンダリング進捗 (0〜1 の f32 のビット)
    render_progress: AtomicU32,
    /// 時刻の基準 (下の ns の起点)
    epoch: Instant,
    /// 出力のコールバックがリングバッファから最後に取った音の、次のフレームが鳴る時刻 (epoch からの ns)。
    /// 今との差が、リングバッファの外 (cpal / OS / デバイス) に残っている音の長さ
    played_until: AtomicU64,
    /// 最後のコールバックのフレーム数と、その先頭が鳴るまでの時間 (ns、playback − callback)。表示用
    cb_frames: AtomicU32,
    cb_delay_ns: AtomicU64,
}

impl Shared {
    /// リングバッファの外 (cpal / OS / デバイス) に残っている音の長さ (秒)。コールバックが無ければ 0
    fn device_latency(&self) -> f64 {
        let until = self.played_until.load(Relaxed) as f64 * 1e-9;
        (until - self.epoch.elapsed().as_secs_f64()).max(0.0)
    }
}

/// 末尾の u64 は依頼の [`Shared::cancels`] (完全停止・作り直しより前の依頼の結果は捨てる)
enum FromWorker {
    /// 譜面ができてレンダリングを始めた (タイトル, ジャンル, キューの譜面か)
    Started(String, GenreId, bool, u64),
    Saved(PathBuf),
    /// レンダリングした曲と、その譜面を保存したファイル (保存に失敗したら None)
    Done(Arc<Song>, Option<PathBuf>, u64),
    Error(String),
}

// ---------------------------------------------------------------------------
// ワーカー (作曲 + レンダリング)
// ---------------------------------------------------------------------------

/// ワーカー (作曲 + レンダリング) のスレッドの優先度
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Priority {
    /// 配信・ゲームに CPU を譲る (既定)。macOS は QoS utility、Windows は BELOW_NORMAL
    #[default]
    Low,
    /// OS の既定のまま (Windows は電力スロットリングの除外だけ行う)
    Normal,
}

impl Priority {
    pub fn parse(s: &str) -> Option<Priority> {
        match s {
            "low" => Some(Priority::Low),
            "normal" => Some(Priority::Normal),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Normal => "normal",
        }
    }
}

/// `--render-threads` の値 (1 以上)
pub fn parse_render_threads(v: &str) -> Result<usize, String> {
    v.parse::<usize>()
        .ok()
        .filter(|&n| n >= 1)
        .ok_or(format!("--render-threads は 1 以上の整数 ('{v}')"))
}

/// 呼んだスレッドの優先度を設定する
#[cfg(target_os = "macos")]
pub fn set_thread_priority(p: Priority) {
    // QOS_CLASS_UTILITY: バックグラウンド処理向け。OBS やゲームに CPU を譲る
    // (Apple Silicon では効率コアに回るので、P コアの全速より遅い。締切までのペース配分で吸収する)
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(qos: u32, relative: i32) -> i32;
    }
    if p == Priority::Low {
        unsafe {
            pthread_set_qos_class_self_np(0x11, 0);
        }
    }
}

/// 呼んだスレッドの優先度を設定する。
///
/// - 低: THREAD_PRIORITY_BELOW_NORMAL (-1)。同じ優先度クラスの通常スレッド (ゲーム・OBS) が CPU を
///   使い切っている間は後回しになるが、空けば普通に回る。THREAD_MODE_BACKGROUND_BEGIN や IDLE は使わない
///   (前者は I/O とメモリの優先度まで下がり、後者はゲームと配信が CPU を使い切っているとほとんど実行されず
///   次の曲が締切に間に合わなくなる)
/// - どちらでも電力スロットリング (EcoQoS) を明示的に外す。Windows 11 は EcoQoS のスレッドを
///   ハイブリッド CPU の E コアに寄せ、クロックも下げるので、締切に間に合う速さが読めなくなる
///   (ペース配分は自前で [`render_duty`] が行う)。優先度を下げるだけなら P コアにも載る
#[cfg(windows)]
pub fn set_thread_priority(p: Priority) {
    #[repr(C)]
    struct PowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(thread: isize, priority: i32) -> i32;
        fn SetThreadInformation(thread: isize, class: i32, info: *const u8, size: u32) -> i32;
    }
    const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
    const THREAD_PRIORITY_NORMAL: i32 = 0;
    // THREAD_INFORMATION_CLASS::ThreadPowerThrottling
    const THREAD_POWER_THROTTLING: i32 = 3;
    // THREAD_POWER_THROTTLING_CURRENT_VERSION / THREAD_POWER_THROTTLING_EXECUTION_SPEED
    let state = PowerThrottlingState {
        version: 1,
        control_mask: 1,
        state_mask: 0, // 0 = 制御するが無効 (常に全速のクロック)
    };
    unsafe {
        let t = GetCurrentThread();
        SetThreadPriority(
            t,
            match p {
                Priority::Low => THREAD_PRIORITY_BELOW_NORMAL,
                Priority::Normal => THREAD_PRIORITY_NORMAL,
            },
        );
        // 古い Windows 10 では失敗するだけ (無視してよい)
        SetThreadInformation(
            t,
            THREAD_POWER_THROTTLING,
            &state as *const _ as *const u8,
            size_of::<PowerThrottlingState>() as u32,
        );
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn set_thread_priority(_: Priority) {
    // ponytail: Linux では優先度を変えていない (スロットリングだけ)。必要なら nice を追加
}

struct Worker {
    supplier: Supplier,
    opts: Arc<Mutex<SupplyOptions>>,
    queue: Arc<Mutex<VecDeque<PathBuf>>>,
    save_dir: PathBuf,
    sh: Arc<Shared>,
    tx: Sender<FromWorker>,
    saved: u64,
    /// いま用意している曲の譜面の保存先
    last_saved: Option<PathBuf>,
    priority: Priority,
    render_threads: usize,
}

impl Worker {
    /// `jobs` は次の曲の依頼: 作曲の前提 ([`Dj::next_after`]) と、依頼したときの [`Shared::cancels`]
    fn run(mut self, jobs: Receiver<(Option<crate::compose::After>, u64)>) {
        set_thread_priority(self.priority);
        while let Ok((after, cancels)) = jobs.recv() {
            // 失敗したら 1 秒おいて次の譜面で再挑戦する
            loop {
                if self.sh.quit.load(Relaxed) {
                    return;
                }
                // 完全停止した: この依頼は捨てて次の依頼を待つ
                if self.sh.cancels.load(Relaxed) != cancels {
                    break;
                }
                // 作曲・描画の panic でこのスレッドが死ぬと、次の曲が永久に来ない。エラーにして次の曲へ進む
                let next = catch_unwind(AssertUnwindSafe(|| self.next_song(&after, cancels)))
                    .unwrap_or_else(|e| {
                        let m = e
                            .downcast_ref::<String>()
                            .map(String::as_str)
                            .or_else(|| e.downcast_ref::<&str>().copied());
                        Err(format!(
                            "作曲・レンダリングの内部エラー: {}",
                            m.unwrap_or("理由不明")
                        ))
                    });
                match next {
                    Ok(Some(song)) => {
                        let path = self.last_saved.take();
                        let _ = self
                            .tx
                            .send(FromWorker::Done(Arc::new(song), path, cancels));
                        break;
                    }
                    // 終了か完全停止 (ループの頭で見分ける)
                    Ok(None) => {}
                    Err(e) => {
                        let _ = self.tx.send(FromWorker::Error(e));
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        }
    }

    /// 次の譜面を取って保存し、レンダリングする (終了要求・完全停止なら None)
    fn next_song(
        &mut self,
        after: &Option<crate::compose::After>,
        cancels: u64,
    ) -> Result<Option<Song>, String> {
        let queued = self.queue.lock().unwrap().pop_front();
        let score = match &queued {
            Some(p) => load_score(p)?,
            None => {
                let mut opts = self.opts.lock().unwrap().clone();
                opts.after = after.clone();
                (self.supplier)(&opts)?
            }
        };
        let after = crate::compose::After::of(&score);
        let _ = self.tx.send(FromWorker::Started(
            score.title.clone(),
            score.genre,
            queued.is_some(),
            cancels,
        ));
        self.last_saved = None;
        match self.save(&score) {
            Ok(p) => {
                self.last_saved = Some(p.clone());
                drop(self.tx.send(FromWorker::Saved(p)))
            }
            Err(e) => drop(self.tx.send(FromWorker::Error(format!("譜面の保存: {e}")))),
        }
        let mut r = Renderer::new(&score).map_err(|e| format!("{}: {e}", score.title))?;
        // 配線の警告 (リミッタの置き忘れ。docs/node_graph.md 4.12) は標準エラーと下端の赤い行に 1 回
        for w in r.warnings() {
            eprintln!("{}: {w}", score.title);
            drop(
                self.tx
                    .send(FromWorker::Error(format!("{}: {w}", score.title))),
            );
        }
        let p = self.priority;
        r.set_threads(self.render_threads, move || set_thread_priority(p));
        let mut pcm = vec![0f32; r.total_frames() as usize * 2];
        let mut pos = 0;
        let mut busy_total = Duration::ZERO;
        while !r.is_done() {
            if self.sh.quit.load(Relaxed) || self.sh.cancels.load(Relaxed) != cancels {
                // 中断したキューの譜面はキューに戻す (完全停止してもキューは残す)
                if let Some(p) = queued {
                    self.queue.lock().unwrap().push_front(p);
                }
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
            let need_in = f64::from_bits(self.sh.need_in.load(Relaxed));
            let duty = render_duty(busy_total.as_secs_f64() / p * (1.0 - p), need_in);
            if duty < 1.0 {
                std::thread::sleep(busy.mul_f64(1.0 / duty - 1.0));
            }
        }
        // 描いた後の知らせ (0 dBFS を超えたサンプル・0 にした NaN と無限大。超えた時だけ。4.12 の 3)
        let over = pcm.iter().filter(|x| x.abs() > 1.0).count();
        if over > 0 || r.nonfinite() > 0 {
            let m = format!(
                "{}: 0 dBFS を超えたサンプル {over}、NaN・無限大 {} (0 にした)",
                score.title,
                r.nonfinite()
            );
            eprintln!("{m}");
            drop(self.tx.send(FromWorker::Error(m)));
        }
        let mut song = Song::new(score.title.clone(), score.genre, r.meta().clone(), pcm);
        song.after = Some(after);
        Ok(Some(song))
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

/// レンダリングの CPU 割合: 残りの計算時間 `rest` 秒 (全速で) を、次の曲が必要になるまでの `need_in` 秒から
/// 余裕を引いた時間で作り終えられる割合。下限 [`RENDER_DUTY`]、余裕が無ければ全速 (1.0)
fn render_duty(rest: f64, need_in: f64) -> f64 {
    let avail = (need_in - READY_MARGIN) / READY_SAFETY;
    if avail <= 0.0 {
        1.0
    } else {
        (rest / avail).clamp(RENDER_DUTY, 1.0)
    }
}

pub fn load_score(p: &Path) -> Result<Score, String> {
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
    /// 出力スレッドへの合図。落とすと出力スレッドがストリームを閉じて終わる (None = NULL_DEVICE)。
    /// cpal の Stream は Send でないプラットフォームがあるので、作った出力スレッドで持ち続ける
    keep: Option<Sender<()>>,
    prod: rtrb::Producer<f32>,
    /// NULL_DEVICE のときはエンジン自身が読み捨てる
    sink: Option<rtrb::Consumer<f32>>,
    viz: rtrb::Consumer<f32>,
    name: String,
    rate: u32,
    /// 出力のバッファのサイズ (フレーム、[`buffer_size_for`])。None = 既定 (OS 任せ)・音を出さない出力
    buffer: Option<u32>,
    resampler: Option<Resampler>,
}

/// テスト用: 開く処理が返ってこないデバイスを模す名前
#[cfg(test)]
const HANG_DEVICE: &str = "__hang__";
/// テスト用: OS の既定のデバイスの代わり (0 = 本物、1 = 開けない、2 = [`NULL_DEVICE`]、3 = [`HANG_DEVICE`])
#[cfg(test)]
static DEFAULT_DEVICE: AtomicU32 = AtomicU32::new(0);

/// 出力を開く。ドライバの中で固まることがある (macOS の Steam Streaming Speakers など) ので、
/// デバイスの検索からストリームの開始までを出力スレッドで行い、結果をチャネルで返す。
/// 呼び出し側は OPEN_TIMEOUT まで待ち、返らなければ諦めて受信口を捨てる。固まった出力スレッドは
/// 回収できないので放置になる (join しない)。後から開けても送信に失敗するので、その場でストリームを閉じて終わる
fn open_output(name: Option<String>, sh: Arc<Shared>) -> Receiver<Result<Output, String>> {
    let (tx, rx) = mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("infinity-bgm output".into())
        .spawn(move || {
            #[cfg(test)]
            let name = match DEFAULT_DEVICE.load(Relaxed) {
                1 if name.is_none() => Some("__none__".into()),
                2 if name.is_none() => Some(NULL_DEVICE.into()),
                3 if name.is_none() => Some(HANG_DEVICE.into()),
                _ => name,
            };
            #[cfg(test)]
            if name.as_deref() == Some(HANG_DEVICE) {
                std::thread::sleep(Duration::from_secs(3600));
            }
            let (keep, closed) = mpsc::channel();
            match build_output(name.as_deref(), &sh) {
                Err(e) => {
                    let _ = tx.send(Err(e));
                }
                Ok((stream, mut out)) => {
                    out.keep = stream.is_some().then_some(keep);
                    // 送れなかった (呼び出し側が諦めた) ときは out と一緒に keep も落ちるので、すぐ閉じる
                    let _ = tx.send(Ok(out));
                    let _ = closed.recv();
                    drop(stream);
                }
            }
        });
    if let Err(e) = spawned {
        let (tx, rx) = mpsc::sync_channel(1);
        let _ = tx.send(Err(format!("出力スレッドを起動できません: {e}")));
        return rx;
    }
    rx
}

/// 待たせる時間の付いた open_output (起動時用)
fn open_output_blocking(name: Option<String>, sh: Arc<Shared>) -> Result<Output, String> {
    let label = name.clone().unwrap_or_else(|| "(既定)".into());
    open_output(name, sh)
        .recv_timeout(OPEN_TIMEOUT)
        .unwrap_or_else(|_| Err(not_responding(&label)))
}

fn not_responding(label: &str) -> String {
    format!(
        "出力デバイス {label} が {} 秒以内に応答しません",
        OPEN_TIMEOUT.as_secs()
    )
}

/// 出力スレッドの本体。NULL_DEVICE ならストリームは None
fn build_output(
    name: Option<&str>,
    sh: &Arc<Shared>,
) -> Result<(Option<cpal::Stream>, Output), String> {
    let ring = |rate: u32| rtrb::RingBuffer::<f32>::new((rate as f64 * RING_SECS) as usize * 2);
    if name == Some(NULL_DEVICE) {
        let (prod, cons) = ring(SAMPLE_RATE);
        let (_, viz) = rtrb::RingBuffer::new(2);
        return Ok((
            None,
            Output {
                keep: None,
                prod,
                sink: Some(cons),
                viz,
                name: NULL_DEVICE.into(),
                rate: SAMPLE_RATE,
                buffer: None,
                resampler: None,
            },
        ));
    }
    let dev = match name {
        None => cpal::default_host().default_output_device(),
        Some(n) => {
            // 応答しないデバイスは output_devices が除いている
            let mut devs = output_devices()?.0;
            let lower = n.to_lowercase();
            let pos = devs.iter().position(|(_, d)| d == n).or_else(|| {
                devs.iter()
                    .position(|(_, d)| d.to_lowercase().contains(&lower))
            });
            pos.map(|i| devs.swap_remove(i).0)
        }
    }
    .ok_or_else(|| {
        format!(
            "出力デバイス {} が見つからないか応答しません",
            name.unwrap_or("(既定)")
        )
    })?;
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
    let supported = *config.buffer_size();
    let mut config = config.config();
    config.buffer_size = buffer_size_for(&supported);
    let (rate, ch) = (config.sample_rate, config.channels as usize);

    // ストリームを作る (リングバッファとコールバックごと。バッファのサイズを断られたら作り直す)
    type Built = (cpal::Stream, rtrb::Producer<f32>, rtrb::Consumer<f32>);
    let build = |config: cpal::StreamConfig| -> Result<Built, cpal::Error> {
        let (prod, mut cons) = ring(rate);
        let (mut viz_prod, viz) = rtrb::RingBuffer::new(rate as usize / 2 * 2);
        let sh2 = sh.clone();
        let sh3 = sh.clone();
        // 音量・一時停止のフェード (約 10 ms)
        let k = 1.0 - (-1.0 / (0.01 * rate as f32)).exp();
        let mut gain = 0f32;
        let mut started = false;
        let fade = ((FLUSH_FADE * rate as f32) as usize).max(1);
        let data_cb = move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
            // リアルタイムスレッド: 確保・ロック・I/O をしない
            let frames = data.len() / ch;
            // この呼び出しで書く音の先頭が鳴るまでの時間 (cpal の見積もり: macOS はデバイスのバッファ +
            // セーフティオフセット + デバイスの遅延、Windows は WASAPI のバッファの残り + ストリームの遅延)
            let ts = info.timestamp();
            let delay = ts.playback.duration_since(ts.callback);
            let until =
                sh2.epoch.elapsed() + delay + Duration::from_secs_f64(frames as f64 / rate as f64);
            sh2.played_until.store(until.as_nanos() as u64, Relaxed);
            sh2.cb_frames.store(frames as u32, Relaxed);
            sh2.cb_delay_ns.store(delay.as_nanos() as u64, Relaxed);
            if sh2.flush.swap(false, Relaxed) {
                // 波形をつかんだ: 先行して書いてある音を短くフェードアウトして捨てる。
                // 続き (エンジンが聞こえていた位置から書き直す) は音量 0 から通常のフェードで戻す
                data.fill(0.0);
                let n = cons.slots() / 2;
                let m = n.min(frames).min(fade);
                if let Ok(chunk) = cons.read_chunk(n * 2) {
                    let (a, b) = chunk.as_slices();
                    let mut it = a.iter().chain(b);
                    for (i, f) in data.chunks_mut(ch).take(m).enumerate() {
                        let w = gain * (1.0 - i as f32 / m as f32);
                        let (l, r) = (*it.next().unwrap() * w, *it.next().unwrap() * w);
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
                }
                gain = 0.0;
                return;
            }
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
        let stream = dev.build_output_stream::<f32, _, _>(
            config,
            data_cb,
            err_cb,
            Some(Duration::from_secs(5)),
        )?;
        Ok((stream, prod, viz))
    };
    let (stream, prod, viz, buffer) = match (build(config), config.buffer_size) {
        (Ok((s, p, v)), b) => (s, p, v, b),
        // 指定のサイズを断られたら既定のサイズで開き直す (音が出なくなるのを避ける)
        (Err(e), cpal::BufferSize::Fixed(n)) => {
            eprintln!(
                "{dev_name}: バッファ {n} フレームで開けないので既定のサイズで開きます ({e})"
            );
            let config = cpal::StreamConfig {
                buffer_size: cpal::BufferSize::Default,
                ..config
            };
            let (s, p, v) = build(config).map_err(|e| format!("{dev_name}: {e}"))?;
            (s, p, v, cpal::BufferSize::Default)
        }
        (Err(e), _) => return Err(format!("{dev_name}: {e}")),
    };
    stream.play().map_err(|e| format!("{dev_name}: {e}"))?;
    let buffer = match buffer {
        cpal::BufferSize::Fixed(n) => Some(n),
        cpal::BufferSize::Default => None,
    };
    eprintln!(
        "出力: {dev_name} ({rate} Hz)、バッファ {} (対応 {})",
        buffer.map_or("既定".into(), |n| format!("{n} フレーム")),
        match supported {
            cpal::SupportedBufferSize::Range { min, max } => format!("{min}〜{max}"),
            cpal::SupportedBufferSize::Unknown => "不明".into(),
        }
    );
    Ok((
        Some(stream),
        Output {
            keep: None,
            prod,
            sink: None,
            viz,
            name: dev_name,
            rate,
            buffer,
            resampler: (rate != SAMPLE_RATE).then(|| Resampler::new(rate)),
        },
    ))
}

/// 出力のバッファの長さ (フレーム) の上限。手で波形を動かしたときの遅れを小さくする (48 kHz で 10 ms)
const MAX_BUFFER_FRAMES: u32 = 480;

/// 出力のバッファのサイズ: デバイスの最小の整数倍のうち [`MAX_BUFFER_FRAMES`] (と最大) を超えない最大。
/// 最小が上限を超えるなら最小。最小が 0 なら上限を最大で切った値。範囲が分からなければ既定 (OS 任せ)
fn buffer_size_for(s: &cpal::SupportedBufferSize) -> cpal::BufferSize {
    match *s {
        cpal::SupportedBufferSize::Range { min, max } => {
            let cap = MAX_BUFFER_FRAMES.min(max);
            let n = cap.checked_div(min).map_or(cap, |k| k * min);
            cpal::BufferSize::Fixed(n.max(min))
        }
        cpal::SupportedBufferSize::Unknown => cpal::BufferSize::Default,
    }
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

#[derive(Default)]
struct Meter {
    peak: [f32; 2],
    sum: [f64; 2],
    n: usize,
}

impl Meter {
    fn feed(&mut self, l: f32, r: f32) {
        for (c, x) in [l, r].into_iter().enumerate() {
            self.peak[c] = self.peak[c].max(x.abs());
            self.sum[c] += (x * x) as f64;
        }
        self.n += 1;
    }

    /// (peak, rms) を返してリセットする
    fn take(&mut self) -> ([f32; 2], [f32; 2]) {
        let n = self.n.max(1) as f64;
        let rms = self.sum.map(|s| (s / n).sqrt() as f32);
        let peak = self.peak;
        (self.peak, self.sum, self.n) = ([0.0; 2], [0.0; 2], 0);
        (peak, rms)
    }
}

// ---------------------------------------------------------------------------
// エンジンスレッド
// ---------------------------------------------------------------------------

/// 画面に出すセクションの名前: ジャンルでの呼び名 → 譜面の名前 → 種類名の順に空でない方
fn section_name(s: &crate::render::SectionMark) -> String {
    match (&s.label, &s.name) {
        (l, _) if !l.is_empty() => l.clone(),
        (_, n) if !n.is_empty() => n.clone(),
        _ => format!("{:?}", s.kind).to_lowercase(),
    }
}

fn track_status(song: &Song, frame: f64, speed: f64) -> TrackStatus {
    let m = &song.meta;
    let f = frame.max(0.0) as u64;
    let key = m.key_at(f);
    TrackStatus {
        title: song.title.clone(),
        genre: song.genre,
        bpm: m.bpm_at(f) * speed,
        speed,
        key: format!("{} {}", key.root, format!("{:?}", key.scale).to_lowercase()),
        length: song.secs(),
        position: frame.max(0.0) / SAMPLE_RATE as f64,
        section: m
            .sections
            .iter()
            .find(|s| s.start <= f && f < s.end)
            .map(section_name),
        bar: m.bar_at(f),
        mood: m.mood,
    }
}

/// 出力フレーム `at` (いま聞こえている位置) のデッキの状態。それより古い記録は捨てる
fn heard(
    hist: &mut VecDeque<(u64, [Option<DeckView>; 2])>,
    at: f64,
) -> Option<[Option<DeckView>; 2]> {
    let i = hist.partition_point(|h| h.0 as f64 <= at).checked_sub(1)?;
    hist.drain(..i);
    let (stamp, decks) = &hist[0];
    let mut decks = decks.clone();
    for d in decks.iter_mut().flatten() {
        if !d.jumpy {
            d.frame += (at - *stamp as f64) * d.speed;
        }
    }
    Some(decks)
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
        flush: AtomicBool::new(false),
        need_in: AtomicU64::new(0),
        quit: AtomicBool::new(false),
        cancels: AtomicU64::new(0),
        render_ns: AtomicU64::new(0),
        render_progress: AtomicU32::new(0),
        epoch: Instant::now(),
        played_until: AtomicU64::new(0),
        cb_frames: AtomicU32::new(0),
        cb_delay_ns: AtomicU64::new(0),
    });
    let mut display_offset = cfg
        .display_offset
        .clamp(-MAX_DISPLAY_OFFSET, MAX_DISPLAY_OFFSET);
    let mut device = cfg.device.clone();
    let mut out = None;
    if !cfg.retry_output {
        match open_output_blocking(device.clone(), sh.clone()) {
            Ok(o) => {
                let mut st = status.lock().unwrap();
                (st.device, st.sample_rate) = (o.name.clone(), o.rate);
                out = Some(o);
            }
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        }
    }
    let _ = ready.send(Ok(()));

    // ワーカー
    let opts = Arc::new(Mutex::new(cfg.supply.clone()));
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
        last_saved: None,
        priority: cfg.priority,
        render_threads: cfg.render_threads,
    };
    let worker = std::thread::Builder::new()
        .name("infinity-bgm render".into())
        .spawn(move || worker.run(job_rx))
        .expect("ワーカースレッドを起動できません");

    let mut dj = Dj::new(cfg.seed);
    dj.set_transition(cfg.transition);
    dj.tempo = cfg.tempo;
    let mut requested = false;
    // 完全停止中 / 停止から再生を押して最初の曲を待っている (届くまで出力は一時停止のまま。空のリングバッファを
    // アンダーランに数えない)
    let (mut stopped, mut starting) = (false, false);
    // 次の曲 (B) がキューの譜面 (作り直さない)
    let mut queued_b = false;
    // 再開する位置 (最初の曲だけ)、再開のフェードインの進み (フレーム)、譜面の保存先 (再生中の曲を引くため)
    let mut resume_at = cfg.resume_at;
    let mut fade_in: Option<usize> = None;
    // 曲は Weak で持つ (Arc だと鳴り終えた曲の PCM を最大 4 曲ぶん抱え続ける)
    let mut paths: VecDeque<(Weak<Song>, PathBuf)> = VecDeque::new();
    let mut viz_on = false;
    let mut meter = Meter::default();
    // 波形表示用: ミキサーのブロックごとの (出力フレーム, デッキの状態)。遅延を差し引いた位置を引くため
    let mut hist: VecDeque<(u64, [Option<DeckView>; 2])> = VecDeque::new();
    // 最後に引いた聞こえている位置 (出力フレーム。戻さない)
    let mut heard_at = f64::NEG_INFINITY;
    let mut buf = vec![0f32; CHUNK * 2];
    let mut res_buf = Vec::with_capacity(CHUNK * 4);
    let (mut last_status, mut last_cpu) = (Instant::now(), Instant::now());
    let (mut mix_ns, mut render_ns_prev) = (0u64, 0u64);
    let (mut render_cpu, mut mixer_cpu) = (0f32, 0f32);
    let mut retry_at = out.is_none().then(Instant::now);
    // 開いている途中の出力: (結果の受信口, 諦める時刻, 開こうとしているデバイス, 指定のデバイスが失敗した理由)。
    // エンジンのループは止めずに待つ (固まるデバイスでもコマンドや終了に応じられるように)
    type Opening = (
        Receiver<Result<Output, String>>,
        Instant,
        Option<String>,
        Option<String>,
    );
    let mut opening: Option<Opening> = None;
    // 今回の試みで、応答しないので諦めたデバイスがある
    let mut hung = false;
    // 出力を開けていない理由 (開けたら消す) と、NOTICE で消すエラー
    let mut fault: Option<String> = None;
    let mut notice: Option<(String, Instant)> = None;
    let mut st = Status::default();
    let mut render_t0 = Instant::now();

    loop {
        // コマンド
        while let Ok(c) = rx.try_recv() {
            match c {
                Command::SetPaused(p) => {
                    stopped &= p;
                    starting = !p && dj.now_playing().is_none() && sh.paused.load(Relaxed);
                    if !starting {
                        sh.paused.store(p, Relaxed);
                    }
                }
                Command::Regenerate => {
                    if !stopped && !queued_b && dj.drop_next() {
                        sh.cancels.fetch_add(1, Relaxed);
                        requested = false;
                        st.rendering = None;
                    }
                }
                Command::Stop => {
                    (stopped, starting, requested) = (true, false, false);
                    queued_b = false;
                    sh.cancels.fetch_add(1, Relaxed);
                    // 先行して書いた音は、音の出る出力ではコールバックがフェードアウトして捨てる
                    if out.as_ref().is_some_and(|o| o.sink.is_none()) {
                        sh.flush.store(true, Relaxed);
                    }
                    sh.paused.store(true, Relaxed);
                    dj.clear();
                    (fade_in, resume_at) = (None, None);
                    paths.clear();
                    hist.clear();
                    st.rendering = None;
                }
                Command::Skip => dj.skip(),
                Command::SetVolume(v) => sh.volume.store(v.clamp(0.0, 1.0).to_bits(), Relaxed),
                Command::SetTransition(k) => dj.set_transition(k),
                Command::Enqueue(p) => queue.lock().unwrap().push_back(p),
                Command::SetDevice(d) => {
                    device = d;
                    out = None;
                    opening = None;
                    retry_at = Some(Instant::now());
                    notice = None;
                }
                Command::SetVisualizer(on) => {
                    viz_on = on;
                    hist.clear();
                }
                Command::SetSupply(o) => *opts.lock().unwrap() = o,
                Command::Grab | Command::SeekTo(_) => {
                    // 先行して書いた分 (まだ聞こえていない) を捨て、聞こえている位置からつかむ
                    let ahead = out.as_ref().filter(|o| o.sink.is_none()).map_or(0.0, |o| {
                        let filled = o.prod.buffer().capacity() - o.prod.slots();
                        filled as f64 / 2.0 * SAMPLE_RATE as f64 / o.rate as f64
                    });
                    let fresh = match c {
                        Command::SeekTo(f) => dj.seek_to(f, ahead),
                        _ => dj.grab(ahead),
                    };
                    if fresh && ahead > 0.0 {
                        sh.flush.store(true, Relaxed);
                    }
                }
                Command::ScrubBy(f) => dj.scrub_by(f),
                Command::Release => dj.release(),
                Command::SetDisplayOffset(s) => {
                    display_offset = s.clamp(-MAX_DISPLAY_OFFSET, MAX_DISPLAY_OFFSET)
                }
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
                // 完全停止より前の依頼の結果は捨てる
                FromWorker::Started(.., g) | FromWorker::Done(.., g)
                    if g != sh.cancels.load(Relaxed) => {}
                FromWorker::Started(t, g, q, _) => {
                    st.rendering = Some((t, g, 0.0));
                    queued_b = q;
                }
                FromWorker::Saved(p) => st.saved = Some(p),
                FromWorker::Done(song, path, _) => {
                    st.render_secs = render_t0.elapsed().as_secs_f64();
                    st.render_lead = dj.secs_until_needed();
                    let first = dj.now_playing().is_none();
                    if let Some(p) = path {
                        paths.push_back((Arc::downgrade(&song), p));
                        if paths.len() > 4 {
                            paths.pop_front();
                        }
                    }
                    let resume = resume_at
                        .take()
                        .filter(|_| first)
                        .map(|secs| bar_floor(&song.meta.bars, secs * SAMPLE_RATE as f64));
                    dj.push(song);
                    if let Some(f) = resume {
                        // 前回の続き: 小節の頭から、フェードインで始める
                        dj.seek(f);
                        fade_in = Some(0);
                    }
                    requested = false;
                    st.rendering = None;
                }
                FromWorker::Error(e) => notice = Some((e, Instant::now())),
            }
        }
        if dj.needs_next() && !requested && !stopped {
            requested = job_tx
                .send((dj.next_after(), sh.cancels.load(Relaxed)))
                .is_ok();
            render_t0 = Instant::now();
        }
        if starting && dj.now_playing().is_some() {
            starting = false;
            sh.paused.store(false, Relaxed);
        }
        // ストリームの異常 (切断など) → 作り直す
        if sh.stream_error.swap(false, Relaxed) {
            fault = Some("出力ストリームのエラー。開き直します".into());
            out = None;
            retry_at = Some(Instant::now());
        }
        if out.is_none() && opening.is_none() && retry_at.is_some_and(|t| Instant::now() >= t) {
            let rx = open_output(device.clone(), sh.clone());
            opening = Some((rx, Instant::now() + OPEN_TIMEOUT, device.clone(), None));
            hung = false;
        }
        if let Some((rx, deadline, target, failed)) = &opening {
            let label = || target.clone().unwrap_or_else(|| "(既定)".into());
            let result = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Empty) if Instant::now() < *deadline => None,
                Err(mpsc::TryRecvError::Empty) => {
                    hung = true;
                    Some(Err(not_responding(&label())))
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(format!("出力デバイス {} を開けません", label())))
                }
            };
            match (result, failed) {
                (None, _) => {}
                (Some(Ok(o)), f) => {
                    fault = None;
                    if let Some(e) = f {
                        let m = format!("{e}。既定のデバイス {} で再生します", o.name);
                        notice = Some((m, Instant::now()));
                    }
                    out = Some(o);
                    (opening, retry_at) = (None, None);
                }
                // 指定のデバイスが開けなければ OS の既定デバイスで続ける (配信を止めないため)
                (Some(Err(e)), None) if target.is_some() => {
                    let rx = open_output(None, sh.clone());
                    opening = Some((rx, Instant::now() + OPEN_TIMEOUT, None, Some(e)));
                }
                (Some(Err(e)), f) => {
                    let e = match f {
                        Some(f) => format!("{f} / {e}"),
                        None => e,
                    };
                    fault = Some(format!("{e}。開けるまで待っています (出力を選び直せます)"));
                    opening = None;
                    // 固まったデバイスは試すたびに出力スレッドが 1 本残るので、間を空ける
                    let wait = Duration::from_secs(if hung { 60 } else { 2 });
                    retry_at = Some(Instant::now() + wait);
                }
            }
        }

        // 上で開き直した直後の出力も見るよう、ここで判定する (音を出さない出力を全速で回し続けないため)
        let null = out.as_ref().is_some_and(|o| o.sink.is_some());
        let need_in = if null { 0.0 } else { dj.secs_until_needed() };
        sh.need_in.store(need_in.to_bits(), Relaxed);

        // ミキサー: リングバッファに空きがある限り先行して書く
        let mut idle = true;
        if let Some(o) = &mut out
            && dj.now_playing().is_some()
        {
            let need = (CHUNK as f64 * o.rate as f64 / SAMPLE_RATE as f64) as usize * 2 + 8;
            // 音を出さない出力では実時間より速く回すが、次の曲が届くまでは待つ (ループ延長にしない)。
            // コマンドやワーカーの結果も見たいので 1 回に回す量を区切る
            // ただし波形をつかんでいる間は回す (待っている位置でつかんでも動かせるように)
            let wait =
                |dj: &Dj| null && requested && dj.secs_until_needed() < 1.0 && !dj.scrubbing();
            let mut budget = if null { 64 } else { usize::MAX };
            // つかんでいる間は先行を短くして、手の動きが早く聞こえるようにする
            let lead = |o: &Output, dj: &Dj| {
                !dj.scrubbing()
                    || o.prod.buffer().capacity() - o.prod.slots()
                        < (SCRUB_LEAD * o.rate as f64) as usize * 2
            };
            // 音を出さない出力: 書く前に読み捨ててメーターにだけ通す。一時停止中は読まない
            // (リングバッファが埋まってミキサーが止まる。音の出る出力と同じく位置が進まない)
            if let Some(sink) = &mut o.sink
                && !sh.paused.load(Relaxed)
                && let Ok(c) = sink.read_chunk(sink.slots())
            {
                let (a, b) = c.as_slices();
                for f in a.as_chunks::<2>().0.iter().chain(b.as_chunks::<2>().0) {
                    meter.feed(f[0], f[1]);
                }
                c.commit_all();
            }
            while o.prod.slots() >= need && budget > 0 && !wait(&dj) && lead(o, &dj) {
                budget -= 1;
                if viz_on {
                    hist.push_back((dj.frames_out(), dj.view()));
                    if hist.len() > HIST_LEN {
                        hist.pop_front();
                    }
                }
                let t = Instant::now();
                dj.process(&mut buf);
                if let Some(n) = &mut fade_in {
                    let len = (RESUME_FADE * SAMPLE_RATE as f64) as usize;
                    for f in buf.chunks_mut(2) {
                        let g = (*n as f32 / len as f32).min(1.0);
                        f[0] *= g;
                        f[1] *= g;
                        *n += 1;
                    }
                    if *n >= len {
                        fade_in = None;
                    }
                }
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
            // 聞こえるまでの遅延 = リングバッファの分 + その外 (cpal / OS / デバイス) の分。
            // 2 つの読み出しの間にコールバックが入ると片方だけ古くなるので、外の分が変わらない間に読む
            let (rate, ring, device) = out.as_ref().map_or((0, 0.0, 0.0), |o| {
                loop {
                    let until = sh.played_until.load(Relaxed);
                    let filled = o.prod.buffer().capacity() - o.prod.slots();
                    let device = sh.device_latency();
                    if sh.played_until.load(Relaxed) == until {
                        break (o.rate, filled as f64 / 2.0 / o.rate as f64, device);
                    }
                }
            });
            // 音を出さない出力は遅延 0 (微調整も使わない)
            let lat = if null {
                0.0
            } else {
                (ring + device + display_offset).max(0.0) * SAMPLE_RATE as f64
            };
            // 音を出さない出力は一時停止中にリングバッファが埋まるが、遅延としては数えない
            st.latency = if null { (0.0, 0.0) } else { (ring, device) };
            st.callback = (
                sh.cb_frames.load(Relaxed),
                sh.cb_delay_ns.load(Relaxed) as f64 * 1e-9,
            );
            st.display_offset = display_offset;
            st.paused = sh.paused.load(Relaxed) && !starting;
            st.stopped = stopped;
            st.next_queued = queued_b && (dj.upcoming().is_some() || st.rendering.is_some());
            st.volume = f32::from_bits(sh.volume.load(Relaxed));
            st.device = out.as_ref().map_or(String::new(), |o| o.name.clone());
            st.sample_rate = rate;
            st.buffer = out.as_ref().and_then(|o| o.buffer);
            let speed = dj.speeds();
            st.current = dj
                .now_playing()
                .map(|(s, f)| track_status(s, f - lat, speed[0]));
            st.next = dj
                .upcoming()
                .map(|(s, f)| track_status(s, f.map_or(0.0, |f| f - lat), speed[1]));
            if let Some(r) = &mut st.rendering {
                r.2 = f32::from_bits(sh.render_progress.load(Relaxed));
            }
            st.transition = dj.transition_info();
            st.skip_waiting = dj.skip_waiting();
            st.forced_transition = dj.forced_transition();
            st.scrub_limit = dj.scrub_limit();
            st.scrubbing = dj.scrubbing();
            st.current_score = dj.now_playing().and_then(|(s, _)| {
                paths
                    .iter()
                    .find(|(p, _)| std::ptr::eq(p.as_ptr(), Arc::as_ptr(s)))
                    .map(|(_, f)| f.clone())
            });
            {
                let o = opts.lock().unwrap();
                st.genres.clone_from(&o.genres);
                st.mood = o.mood;
            }
            st.transitions = dj.completed();
            st.last_transition = dj.last_transition();
            st.peak = peak;
            st.rms = rms;
            st.viz = if viz_on {
                // 聞こえている位置は戻さない。一時停止中はミキサーが止まって位置が変わらない一方、
                // 出力の遅延の見積もり (デバイス側) がコールバックの間隔で揺れるので、そのまま引くと
                // 履歴の先頭より手前を指して None になり、波形が点滅・消える
                heard_at = heard_at.max(dj.frames_out() as f64 - lat);
                heard(&mut hist, heard_at).map(|decks| Viz { at: now, decks })
            } else {
                None
            };
            notice = notice.filter(|(_, t)| t.elapsed() < NOTICE);
            st.error = fault
                .clone()
                .or_else(|| notice.as_ref().map(|(e, _)| e.clone()));
            st.underruns = sh.underruns.load(Relaxed);
            st.xruns = sh.xruns.load(Relaxed);
            st.render_cpu = render_cpu;
            st.mixer_cpu = mixer_cpu;
            st.queued = queue.lock().unwrap().len();
            *status.lock().unwrap() = st.clone();
        }

        // 音を出さない出力でつかんでいる間は、全速で無音を回し続けないよう休む
        if !(null && !idle) || (null && dj.scrubbing()) {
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

    /// [`DEFAULT_DEVICE`] を使うテストを 1 つずつ流す
    static DEFAULT_LOCK: Mutex<()> = Mutex::new(());

    /// 再開位置は、その位置を含む小節の頭に丸める (曲頭より前・最初の小節の前は曲頭)
    #[test]
    fn resume_rounds_down_to_bar() {
        let bars = [0, 1000, 2000, 3000];
        assert_eq!(bar_floor(&bars, 1999.0), 1000.0);
        assert_eq!(bar_floor(&bars, 2000.0), 2000.0);
        assert_eq!(bar_floor(&bars, 1e9), 3000.0);
        assert_eq!(bar_floor(&bars, -5.0), 0.0);
        assert_eq!(bar_floor(&[500, 900], 100.0), 0.0);
    }

    /// 出力のバッファ: 最小の整数倍で 480 を超えない最大。最小が大きければ最小、最大も超えない、分からなければ既定
    #[test]
    fn buffer_size_stays_under_480() {
        use cpal::{BufferSize::*, SupportedBufferSize as S};
        let f = |min, max| buffer_size_for(&S::Range { min, max });
        assert_eq!(f(64, 4096), Fixed(448));
        assert_eq!(f(128, 4096), Fixed(384));
        assert_eq!(f(480, 4096), Fixed(480));
        assert_eq!(f(512, 4096), Fixed(512));
        assert_eq!(f(0, 4096), Fixed(480));
        assert_eq!(f(0, 256), Fixed(256));
        assert_eq!(f(64, 300), Fixed(256));
        assert_eq!(f(15, 4096), Fixed(480));
        assert_eq!(buffer_size_for(&S::Unknown), Default);
    }

    #[test]
    fn default_save_dir_is_scores_under_cwd() {
        let cwd = PathBuf::from("/some/where");
        assert_eq!(save_dir_in(Some(cwd.clone())), cwd.join("scores"));
        assert_eq!(save_dir_in(None), data_save_dir());
    }

    /// 音を出さない出力でエンジン全体 (ワーカー・保存・キュー・コマンド・状態) を回す
    #[test]
    fn engine_runs_headless() {
        let dir = std::env::temp_dir().join(format!("infinity-bgm-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let song = Score::from_yaml(include_str!("../../../tests/fixtures/mini_b.yaml")).unwrap();
        let cfg = Config {
            device: Some(NULL_DEVICE.into()),
            save_dir: Some(dir.clone()),
            display_offset: 0.2,
            ..Config::default()
        };
        let e = Engine::start(cfg, Box::new(move |_| Ok(song.clone()))).unwrap();
        e.send(Command::Enqueue(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/mini_a.yaml"
            )
            .into(),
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
        // 音を出さない出力にはデバイス側の遅延が無い (表示の微調整も使わない)
        assert_eq!(
            (st.latency.1, st.callback.0, st.display_offset),
            (0.0, 0, 0.2)
        );
        let v = st.viz.unwrap();
        assert!(v.decks[0].is_some(), "{v:?}");
        // キューの譜面は 1 回だけ使われ、あとは供給関数の曲。全部保存されている
        let saved: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        let count = |t: &str| saved.iter().filter(|f| f.ends_with(t)).count();
        assert_eq!(count("_Mini_A.yaml"), 1, "{saved:?}");
        assert!(count("_Mini_B.yaml") >= 2, "{saved:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 鳴り終えた曲は解放される (PCM を抱え続けない)。長く動かしてもメモリが増えないように。
    /// 曲の生死は波形 (曲が持つ Arc) の Weak で見る。最後に生きているのは再生中と次の曲の分だけ
    #[test]
    fn finished_songs_are_freed() {
        let dir = std::env::temp_dir().join(format!("infinity-bgm-free-{}", std::process::id()));
        let song = Score::from_yaml(include_str!("../../../tests/fixtures/mini_b.yaml")).unwrap();
        let cfg = Config {
            device: Some(NULL_DEVICE.into()),
            save_dir: Some(dir.clone()),
            ..Config::default()
        };
        let e = Engine::start(cfg, Box::new(move |_| Ok(song.clone()))).unwrap();
        e.send(Command::SetVisualizer(true));
        let mut seen: Vec<Weak<crate::dj::Waveform>> = vec![];
        let t0 = Instant::now();
        // 4 回つないだあと、波形の履歴 (HIST_LEN ブロック) から前の曲が抜けるまで進める
        let st = loop {
            let st = e.status();
            for d in st.viz.iter().flat_map(|v| v.decks.iter().flatten()) {
                if !seen
                    .iter()
                    .any(|w| std::ptr::eq(w.as_ptr(), Arc::as_ptr(&d.wave)))
                {
                    seen.push(Arc::downgrade(&d.wave));
                }
            }
            if st.transitions >= 4
                && st.transition.is_none_or(|t| !t.active)
                && st.current.as_ref().is_some_and(|c| c.position > 5.0)
            {
                break st;
            }
            assert!(t0.elapsed() < Duration::from_secs(180), "{st:?}");
            std::thread::sleep(Duration::from_millis(10));
        };
        let now: Vec<_> = st
            .viz
            .iter()
            .flat_map(|v| v.decks.iter().flatten())
            .collect();
        let stale = seen
            .iter()
            .filter(|w| w.strong_count() > 0)
            .filter(|w| {
                !now.iter()
                    .any(|d| std::ptr::eq(w.as_ptr(), Arc::as_ptr(&d.wave)))
            })
            .count();
        e.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(seen.len() >= 4, "見た曲 {}", seen.len());
        assert_eq!(stale, 0, "鳴り終えた曲がまだ生きている");
    }

    /// 波形をつかむ → 動かす → 離す: つかんでいる間は時間が進まず、動かした分だけ位置が変わり、離すと進み出す。
    /// 音を出さない出力が「次の曲のレンダリング待ち」で止まっている位置でつかんでも動かせる
    /// (2 曲目の作曲をわざと止めて、必ずその状態でつかむ)。待ちは固定の時間ではなく条件で (高負荷でも安定するように)
    #[test]
    fn grab_and_scrub_headless() {
        let dir = std::env::temp_dir().join(format!("infinity-bgm-scrub-{}", std::process::id()));
        let song = Score::from_yaml(include_str!("../../../tests/fixtures/mini_b.yaml")).unwrap();
        let cfg = Config {
            device: Some(NULL_DEVICE.into()),
            save_dir: Some(dir.clone()),
            ..Config::default()
        };
        // 2 曲目以降は go が立つまで返さない (テストが失敗しても終了を待たせないよう 90 秒で諦める)
        let go = Arc::new(AtomicBool::new(false));
        let (go2, mut calls) = (go.clone(), 0);
        let sup: Supplier = Box::new(move |_| {
            calls += 1;
            let t0 = Instant::now();
            while calls > 1 && !go2.load(Relaxed) && t0.elapsed() < Duration::from_secs(90) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(song.clone())
        });
        let e = Engine::start(cfg, sup).unwrap();
        // 途中で失敗しても、e より先に落ちて go を立てる (終了がワーカーの 90 秒の待ちを待たないように)
        struct Release(Arc<AtomicBool>);
        impl Drop for Release {
            fn drop(&mut self) {
                self.0.store(true, Relaxed);
            }
        }
        let _release = Release(go.clone());
        e.send(Command::SetVisualizer(true));
        let wait = |what: &str, f: &dyn Fn(&Status) -> bool| {
            let t0 = Instant::now();
            loop {
                let st = e.status();
                if f(&st) {
                    return st;
                }
                assert!(t0.elapsed() < Duration::from_secs(60), "{what}: {st:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let pos = |st: &Status| st.current.as_ref().map_or(-1.0, |c| c.position);
        // 位置が止まるまで待つ (同じ位置が 0.2 秒続く)
        let settle = || {
            let mut last = (pos(&e.status()), Instant::now());
            let t_stop = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(50));
                let p = pos(&e.status());
                if p == last.0 && last.1.elapsed() > Duration::from_millis(200) {
                    return p;
                }
                if p != last.0 {
                    last = (p, Instant::now());
                }
                // 位置が動き続けても (止まらなくても) 上限で失敗させる
                assert!(
                    t_stop.elapsed() < Duration::from_secs(60),
                    "止まらない: {p}"
                );
            }
        };
        // 次の曲の締切の 1 秒前で止まる
        wait("曲が始まる", &|st| pos(st) > 5.0 && st.next.is_none());
        let p0 = settle();
        e.send(Command::Grab);
        let st = wait("つかむ", &|st| st.scrubbing);
        assert!((pos(&st) - p0).abs() < 0.01, "{p0} {st:?}");
        assert!(st.scrub_limit > p0 * SAMPLE_RATE as f64);
        for _ in 0..10 {
            e.send(Command::ScrubBy(-0.5 * SAMPLE_RATE as f64));
        }
        let st = wait("5 秒戻る", &|st| (pos(st) - (p0 - 5.0)).abs() < 0.01);
        let p1 = pos(&st);
        // つかんだまま止めている間は進まない (ミキサーは回っている)
        std::thread::sleep(Duration::from_millis(200));
        let st = e.status();
        assert!((pos(&st) - p1).abs() < 0.01 && st.scrubbing, "{p1} {st:?}");
        e.send(Command::Release);
        wait("離すと進み出す", &|st| {
            !st.scrubbing && pos(st) > p1 + 0.5
        });
        // 一気に飛ぶ: 受け付けて通常再生へ戻る (音を出さない出力は実時間より速く回るので、飛んだ先の位置は
        // ここでは見ない。位置とクロスフェードは dj::tests::seek_to_jumps_with_crossfade)
        e.send(Command::SeekTo(SAMPLE_RATE as f64));
        std::thread::sleep(Duration::from_millis(100));
        wait("飛んだ後に通常再生へ戻る", &|st| !st.scrubbing);
        go.store(true, Relaxed);
        wait("次の曲が届く", &|st| {
            st.next.is_some() || st.transitions > 0
        });
        // 一時停止: 音を出さない出力でも位置が止まり、止まったまま (待ちではなく一時停止で)。波形の位置も出続ける
        e.send(Command::SetPaused(true));
        wait("一時停止", &|st| st.paused);
        let p2 = settle();
        std::thread::sleep(Duration::from_millis(300));
        let st = e.status();
        assert!(pos(&st) == p2 && st.viz.is_some(), "{p2} {st:?}");
        e.send(Command::SetPaused(false));
        wait("再開すると進み出す", &|st| pos(st) != p2);
        e.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 次の曲の作り直し: 作曲中の 2 曲目を捨てて 3 曲目を作る。A は途切れず進み、2 曲目は一度も B・A にならない
    #[test]
    fn regenerate_next_headless() {
        let dir = std::env::temp_dir().join(format!("infinity-bgm-regen-{}", std::process::id()));
        let song = Score::from_yaml(include_str!("../../../tests/fixtures/mini_b.yaml")).unwrap();
        let cfg = Config {
            device: Some(NULL_DEVICE.into()),
            save_dir: Some(dir.clone()),
            ..Config::default()
        };
        // n 曲目の題は S{n}。2 曲目の作曲は go が立つまで返さない (90 秒で諦める)
        let go = Arc::new(AtomicBool::new(false));
        let calls = Arc::new(AtomicU64::new(0));
        let (go2, calls2) = (go.clone(), calls.clone());
        let sup: Supplier = Box::new(move |_| {
            let n = calls2.fetch_add(1, Relaxed) + 1;
            let t0 = Instant::now();
            while n == 2 && !go2.load(Relaxed) && t0.elapsed() < Duration::from_secs(90) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let mut s = song.clone();
            s.title = format!("S{n}");
            Ok(s)
        });
        let e = Engine::start(cfg, sup).unwrap();
        let title = |t: &Option<TrackStatus>| t.as_ref().map_or(String::new(), |t| t.title.clone());
        let t0 = Instant::now();
        while calls.load(Relaxed) < 2 || e.status().current.is_none() {
            assert!(t0.elapsed() < Duration::from_secs(60), "{:?}", e.status());
            std::thread::sleep(Duration::from_millis(10));
        }
        let p0 = e.status().current.unwrap().position;
        e.send(Command::Regenerate);
        // 受け付けてから 2 曲目の作曲を返させる (捨てられる)
        std::thread::sleep(Duration::from_millis(100));
        go.store(true, Relaxed);
        let t0 = Instant::now();
        let st = loop {
            let st = e.status();
            let names = [title(&st.current), title(&st.next)];
            assert!(!names.iter().any(|n| n == "S2"), "{st:?}");
            assert!(st.rendering.as_ref().is_none_or(|r| r.0 != "S2"), "{st:?}");
            if names[1] == "S3" || names[0] == "S3" {
                break st;
            }
            assert!(t0.elapsed() < Duration::from_secs(60), "{st:?}");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(st.underruns == 0 && !st.next_queued, "{st:?}");
        // A は止まらずに進んでいた (S3 に繋いだ後でもよい)
        assert!(
            st.transitions > 0 || st.current.as_ref().is_some_and(|c| c.position > p0),
            "{p0} {st:?}"
        );
        e.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 完全停止 → デッキが空・無音・作曲が止まる (作曲中の次の曲は捨てる) → 再生で新しい曲から復帰
    #[test]
    fn stop_and_restart_headless() {
        let dir = std::env::temp_dir().join(format!("infinity-bgm-stop-{}", std::process::id()));
        let song = Score::from_yaml(include_str!("../../../tests/fixtures/mini_b.yaml")).unwrap();
        let cfg = Config {
            device: Some(NULL_DEVICE.into()),
            save_dir: Some(dir.clone()),
            ..Config::default()
        };
        // 2 曲目の作曲は go が立つまで返さない (停止したときに作曲中にするため。90 秒で諦める)
        let go = Arc::new(AtomicBool::new(false));
        let calls = Arc::new(AtomicU64::new(0));
        let (go2, calls2) = (go.clone(), calls.clone());
        let sup: Supplier = Box::new(move |_| {
            let n = calls2.fetch_add(1, Relaxed) + 1;
            let t0 = Instant::now();
            while n == 2 && !go2.load(Relaxed) && t0.elapsed() < Duration::from_secs(90) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(song.clone())
        });
        let e = Engine::start(cfg, sup).unwrap();
        let wait = |what: &str, f: &dyn Fn(&Status) -> bool| {
            let t0 = Instant::now();
            loop {
                let st = e.status();
                if f(&st) {
                    return st;
                }
                assert!(t0.elapsed() < Duration::from_secs(60), "{what}: {st:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        wait("曲が始まり、2 曲目を作曲中", &|st| {
            st.current.is_some() && calls.load(Relaxed) == 2
        });
        e.send(Command::Stop);
        wait("止まる", &|st| st.stopped && st.current.is_none());
        // 作曲中だった 2 曲目を返させても、捨てて次を頼まない (停止中は作曲もレンダリングもしない)
        go.store(true, Relaxed);
        std::thread::sleep(Duration::from_millis(500));
        let st = e.status();
        assert!(
            st.paused && st.next.is_none() && st.rendering.is_none(),
            "{st:?}"
        );
        assert_eq!((st.peak, calls.load(Relaxed)), ([0.0; 2], 2), "{st:?}");
        // 再生: 新しい曲 (3 回目の作曲) から始め直す
        e.send(Command::SetPaused(false));
        let st = wait("新しい曲で復帰", &|st| {
            st.current.as_ref().is_some_and(|c| c.position > 0.5)
        });
        assert!(
            !st.stopped && !st.paused && calls.load(Relaxed) >= 3,
            "{st:?}"
        );
        e.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 供給が 1 回 panic・1 回失敗しても、エラーを出して次の曲へ進み、エラーはしばらくして消える
    #[test]
    fn recovers_from_panic_and_error() {
        let dir = std::env::temp_dir().join(format!("infinity-bgm-panic-{}", std::process::id()));
        let song = Score::from_yaml(include_str!("../../../tests/fixtures/mini_b.yaml")).unwrap();
        let cfg = Config {
            device: Some(NULL_DEVICE.into()),
            save_dir: Some(dir.clone()),
            ..Config::default()
        };
        let mut calls = 0;
        let sup: Supplier = Box::new(move |_| {
            calls += 1;
            match calls {
                2 => panic!("テストの panic"),
                3 => Err("テストの失敗".into()),
                _ => Ok(song.clone()),
            }
        });
        let e = Engine::start(cfg, sup).unwrap();
        let wait = |f: &dyn Fn(&Status) -> bool| {
            let t0 = Instant::now();
            loop {
                let st = e.status();
                if f(&st) {
                    return;
                }
                assert!(t0.elapsed() < Duration::from_secs(60), "{st:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let has = |st: &Status, t: &str| st.error.as_deref().is_some_and(|e| e.contains(t));
        wait(&|st| has(st, "テストの panic"));
        wait(&|st| has(st, "テストの失敗"));
        wait(&|st| st.transitions >= 1 && st.error.is_none());
        e.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 出力を開けなくても始める ([`Config::retry_output`]): 開けない間は曲を進めず、開けるようになったら自動で鳴り出す
    #[test]
    fn waits_for_output() {
        let dir = std::env::temp_dir().join(format!("infinity-bgm-wait-{}", std::process::id()));
        let song = Score::from_yaml(include_str!("../../../tests/fixtures/mini_b.yaml")).unwrap();
        let cfg = Config {
            save_dir: Some(dir.clone()),
            retry_output: true,
            ..Config::default()
        };
        let _guard = DEFAULT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        DEFAULT_DEVICE.store(1, Relaxed);
        let e = Engine::start(cfg, Box::new(move |_| Ok(song.clone()))).unwrap();
        let wait = |f: &dyn Fn(&Status) -> bool| {
            let t0 = Instant::now();
            loop {
                let st = e.status();
                if f(&st) {
                    return st;
                }
                assert!(t0.elapsed() < Duration::from_secs(60), "{st:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        // 次の曲まで用意できても、位置は曲頭のまま
        let st = wait(&|st| st.next.is_some() && st.error.is_some());
        let at = st.current.as_ref().map(|c| c.position);
        assert_eq!((st.device.as_str(), at, st.transitions), ("", Some(0.0), 0));
        DEFAULT_DEVICE.store(2, Relaxed);
        let st = wait(&|st| st.transitions >= 1);
        assert!(st.error.is_none(), "{st:?}");
        assert_eq!(st.device, NULL_DEVICE);

        // 固まったデバイスは 2 秒では試し直さず、手で選び直したらすぐ試す
        DEFAULT_DEVICE.store(3, Relaxed);
        e.send(Command::SetDevice(None));
        wait(&|st| {
            st.error
                .as_deref()
                .is_some_and(|e| e.contains("応答しません"))
        });
        DEFAULT_DEVICE.store(2, Relaxed);
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(e.status().device, "");
        e.send(Command::SetDevice(None));
        let t0 = Instant::now();
        wait(&|st| st.device == NULL_DEVICE);
        assert!(t0.elapsed() < Duration::from_secs(2));
        DEFAULT_DEVICE.store(0, Relaxed);
        e.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 返らない問い合わせは PROBE のタイムアウトで外れ、ほかは結果が取れる。全部返れば待たない
    #[test]
    fn probe_skips_hung_jobs() {
        let job = |ms: u64, v: u32| -> Job<u32> {
            Box::new(move || {
                std::thread::sleep(Duration::from_millis(ms));
                v
            })
        };
        let t0 = Instant::now();
        let r = run_with_timeout(
            vec![job(0, 1), job(60_000, 2), job(10, 3)],
            Duration::from_millis(300),
        );
        let dt = t0.elapsed();
        assert_eq!(r, vec![Some(1), None, Some(3)]);
        assert!(
            dt >= Duration::from_millis(300) && dt < Duration::from_secs(1),
            "{dt:?}"
        );
        let t0 = Instant::now();
        let r = run_with_timeout(vec![job(0, 1), job(10, 2)], Duration::from_secs(10));
        assert_eq!(r, vec![Some(1), Some(2)]);
        assert!(t0.elapsed() < Duration::from_millis(500));
    }

    /// 開く処理が返らないデバイス: 起動ならエラー、再生中の切り替えならエンジンは止まらずにエラーを出し、
    /// 別のデバイスに切り替えられ、終了も待たされない
    #[test]
    fn hung_device_does_not_stall_engine() {
        let _guard = DEFAULT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        DEFAULT_DEVICE.store(0, Relaxed);
        let song = Score::from_yaml(include_str!("../../../tests/fixtures/mini_b.yaml")).unwrap();
        let dir = std::env::temp_dir().join(format!("infinity-bgm-hang-{}", std::process::id()));
        let cfg = |d: &str| Config {
            device: Some(d.into()),
            save_dir: Some(dir.clone()),
            volume: 0.0, // 既定のデバイスに戻ったときに音を出さない
            ..Config::default()
        };
        let sup = || -> Supplier {
            let s = song.clone();
            Box::new(move |_| Ok(s.clone()))
        };
        let t0 = Instant::now();
        let err = Engine::start(cfg(HANG_DEVICE), sup()).err().unwrap();
        assert!(err.contains("応答しません"), "{err}");
        assert!(t0.elapsed() < OPEN_TIMEOUT + Duration::from_secs(1));

        let e = Engine::start(cfg(NULL_DEVICE), sup()).unwrap();
        e.send(Command::SetDevice(Some(HANG_DEVICE.into())));
        let wait = |f: &dyn Fn(&Status) -> bool| {
            let t0 = Instant::now();
            loop {
                let st = e.status();
                if f(&st) {
                    return st;
                }
                assert!(t0.elapsed() < Duration::from_secs(20), "{st:?}");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        // 既定のデバイスに戻る (この環境に出力が無ければそのエラーも並ぶ)
        let st = wait(&|st| {
            st.error
                .as_deref()
                .is_some_and(|e| e.contains("応答しません"))
        });
        assert!(t0.elapsed() < Duration::from_secs(20), "{st:?}");
        e.send(Command::SetDevice(Some(NULL_DEVICE.into())));
        wait(&|st| st.device == NULL_DEVICE);
        let t0 = Instant::now();
        e.shutdown();
        assert!(t0.elapsed() < Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn heard_picks_deck_state_at_output_position() {
        let w = Arc::new(crate::dj::Waveform::default());
        let d = |frame, jumpy| {
            Some(DeckView {
                wave: w.clone(),
                frame,
                speed: 0.5,
                jumpy,
                cues: vec![],
            })
        };
        let mut h = VecDeque::from([
            (0, [d(100.0, false), None]),
            (1024, [d(612.0, false), d(5.0, true)]),
            (2048, [d(1124.0, false), None]),
        ]);
        let v = heard(&mut h, 1500.0).unwrap();
        // 1024 フレーム目の記録から 476 フレーム進める (位置が飛ぶデッキは進めない)
        assert_eq!(v[0].as_ref().unwrap().frame, 612.0 + 476.0 * 0.5);
        assert_eq!(v[1].as_ref().unwrap().frame, 5.0);
        assert_eq!(h.len(), 2);
        assert!(heard(&mut h, 10.0).is_none());
    }

    #[test]
    fn render_duty_meets_deadline() {
        // 余裕があれば下限、足りなければ必要な分だけ上げ、間に合わなければ全速
        assert_eq!(render_duty(5.0, 120.0), RENDER_DUTY);
        let d = render_duty(30.0, 105.0);
        assert!((d - 0.5).abs() < 1e-9, "{d}");
        assert_eq!(render_duty(30.0, 20.0), 1.0);
        assert_eq!(render_duty(1.0, 0.0), 1.0);
        assert_eq!(render_duty(1.0, f64::INFINITY), RENDER_DUTY);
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
    fn section_name_prefers_label() {
        let mut s = crate::render::SectionMark {
            kind: crate::score::SectionKind::Drop,
            name: String::new(),
            label: String::new(),
            bar: 1,
            bars: 8,
            start: 0,
            end: 0,
        };
        assert_eq!(super::section_name(&s), "drop");
        s.name = "drop A".into();
        assert_eq!(super::section_name(&s), "drop A");
        s.label = "メイン・ドロップ".into();
        assert_eq!(super::section_name(&s), "メイン・ドロップ");
    }
}
