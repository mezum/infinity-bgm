//! GUI (AntiWebUI)。配信の横に置いておく小さな操作・表示ウィンドウ。
//!
//! - エンジンとは [`Command`] の送信と [`Engine::status`] (約 20 Hz で更新) の読み出しだけでやり取りする
//! - 状態の取り込みは UI スレッドのタイマー 1 本 ([`poll`])。可視化 ON で設定の周期 ([`VizRate`]、既定 30 Hz)、OFF で 4 Hz。
//!   テキストは 4 Hz に間引き、値が変わった signal だけ set する (AntiWebUI は変化があったときだけ描く)
//! - 可視化は L/R メーターと、CDJ 風の 2 デッキの拡大波形 + 全体波形 (SVG の path で可視範囲だけ描く)。
//!   エンジンの位置は約 20 Hz なので、描くたびに「位置 + 経過時間 × 速度」で補間する
//! - 進捗のバーは `progress_bar` (200 ms のアニメ付き) を使わず素の div
//! - 窓が隠れている間 (macOS の occlusionState) は AntiWebUI 側が描画しない
#![allow(unknown_lints, float_literal_f32_fallback)]

use crate::dj::{DeckView, TransitionInfo, TransitionKind, WAVE_STEP, Waveform};
use crate::engine::{self, Command, Config, Engine, NULL_DEVICE, Status, Supplier, TrackStatus};
use crate::render::SAMPLE_RATE;
use anti_webui::prelude::svg::Transform;
use anti_webui::prelude::svg::kurbo::BezPath;
use anti_webui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// 可視化 ON のときの既定の周期 (`--scrub-after` とテスト用。画面の周期は設定の [`VizRate`])
const VIZ_PERIOD: Duration = VizRate::Hz30.period();
/// 可視化 OFF のときの取り込み周期 (4 Hz)。テキストは常にこの頻度
const TEXT_PERIOD: Duration = Duration::from_millis(250);
/// 拡大波形の縮尺: 幅 790 px に 14 秒 (前の既定の窓 880×720 での幅) (128 BPM で約 7.5 小節)
const PX_PER_SEC: f64 = 790.0 / 14.0;
/// 拡大波形に入る実時間の範囲 (秒)。これを外れる幅では縮尺を変える
const MIN_SECS: f64 = 6.0;
const MAX_SECS: f64 = 24.0;
/// 拡大波形の 1 列の幅 (px) と、1 本の path の列数の上限 (極端に広い窓で点数が増えすぎないように)
const COL: f64 = 3.0;
const MAX_COLS: usize = 640;
/// 全体波形の列数の上限 (1 px 1 列。これより広い窓では 1 列を広げる)
const MAX_OVER_COLS: usize = 1200;
/// 全体波形の高さ (px。大きい窓では [`Layout::zoom`] 倍)
const OVER_H: f64 = 14.0;
/// 窓の最小の大きさ (論理 px)。macOS は窓の最小サイズとして、それ以外はレイアウトの最小として使う
pub const MIN_WINDOW: (f32, f32) = (400.0, 240.0);
/// 既定の窓の大きさ (論理 px。枠・タイトルバーを除いた中身。全カードと 240 px の波形が切れずに入る)
pub const DEFAULT_WINDOW: (f32, f32) = (960.0, 560.0);
const SR: f64 = SAMPLE_RATE as f64;

pub use crate::genre_prefs::GenreToggles;
use crate::genre_prefs::{self, GenrePrefs};
use crate::theme::{self, ThemeMode, VizRate, pal};

// ---------------------------------------------------------------------------
// 曲の供給
// ---------------------------------------------------------------------------

/// 曲の供給関数。指定の譜面 `files` を先に使い、尽きたら有効なジャンル (空なら全ジャンル) からランダムに 1 曲ずつ作曲する。
/// `history` (前回までに鳴った曲の譜面。古い順) と `files` の曲は、作曲する曲が直近の曲と似ないように覚えておく
/// ([`crate::compose::Endless::note`])。読めない履歴は飛ばす
pub fn supplier(seed: u64, files: Vec<String>, history: Vec<std::path::PathBuf>) -> Supplier {
    let mut compose = crate::compose::Endless::new(seed);
    let mut files = files.into_iter();
    let mut history = Some(history);
    Box::new(move |o| {
        for p in history.take().into_iter().flatten() {
            if let Ok(s) = engine::load_score(&p) {
                compose.note(&s);
            }
        }
        if let Some(f) = files.next() {
            let y = std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?;
            let s = crate::Score::from_yaml(&y).map_err(|e| format!("{f}: {e}"))?;
            compose.note(&s);
            return Ok(s);
        }
        let s = compose.next(&o.genres, o.after.as_ref(), o.mood);
        if compose.rerolls > 0 {
            eprintln!(
                "直近の曲と似ないよう選び直した: {} 回 ({})",
                compose.rerolls, s.title
            );
        }
        Ok(s)
    })
}

/// ジャンルの ON/OFF と明るさの設定 → 供給設定。全 OFF は空 (= 全ジャンル扱い)
pub fn supply_options(on: &[bool], mood: Option<i8>) -> engine::SupplyOptions {
    engine::SupplyOptions {
        genres: crate::compose::genres()
            .iter()
            .zip(on)
            .filter(|(_, on)| **on)
            .map(|(d, _)| d.id)
            .collect(),
        after: None,
        mood,
    }
}

// ---------------------------------------------------------------------------
// 表示用の整形 (純粋関数)
// ---------------------------------------------------------------------------

fn mmss(t: f64) -> String {
    let t = t.max(0.0) as u64;
    format!("{}:{:02}", t / 60, t % 60)
}

/// 1 曲分の表示
#[derive(Debug, Clone, PartialEq, Default)]
struct TrackView {
    title: String,
    genre: String,
    /// 実際のテンポ (伸縮していれば倍率も)
    tempo: String,
    /// キー・明るさ
    meta: String,
    /// セクション
    place: String,
    /// 経過/全長・小節
    time: String,
}

impl TrackView {
    fn new(t: Option<&TrackStatus>, empty: &str) -> TrackView {
        let Some(t) = t else {
            return TrackView {
                title: empty.into(),
                ..TrackView::default()
            };
        };
        TrackView {
            title: t.title.clone(),
            genre: crate::compose::genre_label(t.genre).into(),
            // 実際のテンポ。伸縮・可変速で本来のテンポから 0.05% 以上ずれていれば倍率も出す
            tempo: match t.speed {
                v if (v - 1.0).abs() < 0.0005 => format!("{:.0} bpm", t.bpm),
                v => format!("{:.1} bpm ({:+.2}%)", t.bpm, (v - 1.0) * 100.0),
            },
            meta: match t.mood {
                Some(m) => format!("{} · 明るさ {:+.1}", t.key, m.brightness),
                None => t.key.clone(),
            },
            place: t.section.clone().unwrap_or_else(|| "-".into()),
            time: format!("{}/{}・{} 小節目", mmss(t.position), mmss(t.length), t.bar),
        }
    }
}

/// `a` と `b` を `sep` でつなぐ (曲が無くて空なら空)
fn join(a: String, sep: &str, b: String) -> String {
    if a.is_empty() { b } else { a + sep + &b }
}

fn quant(x: f64, steps: f64) -> f32 {
    ((x.clamp(0.0, 1.0) * steps).round() / steps) as f32
}

/// トランジションの表示 (文, 進捗 0〜1)。`skip_waiting` はスキップを受けて次の曲を待っている
fn transition_text(t: Option<&TransitionInfo>, done: u64, skip_waiting: bool) -> (String, f32) {
    let Some(t) = t else {
        if skip_waiting {
            return (
                "スキップ: 次の曲のレンダリング待ち (届き次第つなぐ)".into(),
                0.0,
            );
        }
        return (format!("予定なし (完了 {done} 回)"), 0.0);
    };
    let mut name = match t.loop_bars {
        n if n > 0 && !t.waiting => format!("{} {n} 小節", t.kind.label()),
        _ => t.kind.label().to_string(),
    };
    if let Some(w) = t.wanted {
        name += &format!(" ({}の代わり)", w.label());
    }
    let head = if t.skip { "スキップ: " } else { "" };
    let p = quant(t.progress as f64, 100.0);
    match (t.active, t.waiting) {
        (true, true) => (
            format!("{head}次の曲待ち ({} 小節ループで延長中)", t.loop_bars),
            p,
        ),
        (true, false) => (format!("{head}{name} 進行中 {:.0}%", p * 100.0), p),
        _ => (
            format!(
                "{head}次は {name} · 開始まで {:.0} 秒",
                t.starts_in.max(0.0)
            ),
            0.0,
        ),
    }
}

/// 「次の曲」のカードの下端の行とゲージ (文, 進捗 0〜1, つなぎか)。つなぎの最中 (橙) > レンダリング中 (紫) >
/// つなぎの予定 (文だけ、ゲージは空) の順。次の曲待ちのループ延長・スキップ待ちはレンダリングの方に添える
fn next_foot(s: &Status) -> (String, f32, bool) {
    let t = s.transition.as_ref();
    if s.stopped {
        return ("停止中 (再生で新しい曲から始める)".into(), 0.0, false);
    }
    if let Some(t) = t.filter(|t| t.active && !t.waiting) {
        let (text, p) = transition_text(Some(t), s.transitions, false);
        return (format!("つなぎ: {text}"), p, true);
    }
    if let Some((_, _, p)) = &s.rendering {
        let wait = if s.skip_waiting {
            " · 届き次第スキップ"
        } else if t.is_some_and(|t| t.waiting) {
            " · ループで延長中"
        } else {
            ""
        };
        return (
            format!("レンダリング中 {:.0}%{wait}", p * 100.0),
            quant(*p as f64, 100.0),
            false,
        );
    }
    match (t, &s.next) {
        (Some(_), _) => {
            let (text, _) = transition_text(t, s.transitions, s.skip_waiting);
            (format!("つなぎ: {text}"), 0.0, true)
        }
        (None, Some(_)) => ("準備完了".into(), 0.0, false),
        (None, None) => ("作曲中".into(), 0.0, false),
    }
}

/// 出力先 (設定のカードと設定のダイアログに出す)
fn output_text(s: &Status) -> String {
    match s.buffer {
        Some(n) => format!("{} ({} Hz · バッファ {n})", s.device, s.sample_rate),
        None => format!("{} ({} Hz)", s.device, s.sample_rate),
    }
}

/// 音切れの回数 (設定のダイアログに出す)
fn load_text(s: &Status) -> String {
    format!("アンダーラン {} · xrun {}", s.underruns, s.xruns)
}

/// リニア振幅 → メーターの高さ (-60〜0 dBFS を 0〜1、1/200 に丸める)
fn meter_unit(x: f32) -> f32 {
    quant(((20.0 * (x + 1e-9).log10() + 60.0) / 60.0) as f64, 200.0)
}

// ---------------------------------------------------------------------------
// 波形の図形 (純粋関数)
// ---------------------------------------------------------------------------

/// 拡大波形の大きさ (論理 px)。窓の大きさに合わせて変わる ([`deck_panel`] の on_resized)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Geo {
    w: f64,
    h: f64,
}

impl Geo {
    /// 幅に入る実時間 (秒)。既定の幅 (790 px で 14 秒) と同じ縮尺で、広いほど長く見せる。
    /// [`MIN_SECS`]〜[`MAX_SECS`] の外は縮尺の方を変える (広い窓では細かく、狭い窓では粗く)
    fn secs(&self) -> f64 {
        (self.w / PX_PER_SEC).clamp(MIN_SECS, MAX_SECS)
    }

    /// 拡大波形の 1 列の幅 (px)。[`COL`] px、列数が [`MAX_COLS`] を超える幅ではそれに収まる幅
    fn col(&self) -> f64 {
        COL.max(self.w / MAX_COLS as f64)
    }
}

/// 拡大波形での曲のフレーム位置 → 横位置 (px)。デッキの現在位置が中央、幅が [`Geo::secs`] 秒の実時間
fn deck_x(d: &DeckView, frame: f64, g: Geo) -> f64 {
    g.w / 2.0 + (frame - d.frame) / (d.speed.max(1e-3) * SR) / g.secs() * g.w
}

/// [`deck_x`] の逆
fn deck_frame(d: &DeckView, x: f64, g: Geo) -> f64 {
    d.frame + (x - g.w / 2.0) / g.w.max(1.0) * g.secs() * d.speed.max(1e-3) * SR
}

/// 上下対称の塗りの波形。`cols` は列の (中心の横位置, 振幅 0〜1)、`x0`〜`x1` が塗りの左右の端
fn envelope(cols: &[(f64, f32)], x0: f64, x1: f64, h: f64) -> BezPath {
    let mut p = BezPath::new();
    let y = |a: f32| a as f64 * 0.92 * h / 2.0;
    p.move_to((x0, h / 2.0));
    for &(x, a) in cols {
        p.line_to((x, h / 2.0 - y(a)));
    }
    p.line_to((x1, h / 2.0));
    for &(x, a) in cols.iter().rev() {
        p.line_to((x, h / 2.0 + y(a)));
    }
    p.close_path();
    p
}

/// 拡大波形の 1 列が受け持つ曲のフレーム数 ([`Geo::col`] px 分以上)。[`WAVE_STEP`] の倍数に切り上げるので、
/// 再生位置にはよらず、窓の幅か速度 (テンポ合わせ) が大きく変わったときだけ段で変わる
fn deck_col_frames(d: &DeckView, g: Geo) -> f64 {
    let step = WAVE_STEP as f64;
    (frames_per_px(d, g) * g.col() / step).ceil().max(1.0) * step
}

/// 拡大波形の列: (曲頭からの列番号, 中心の横位置, 振幅)。列の区切りは曲の時間に固定した格子
/// (曲頭から [`deck_col_frames`] ごと) で、スクロールは各列の横位置 (小数 px) が動くだけ。
/// 画面の列で区切ると、再生位置が列の幅の整数倍でない限りフレームごとに集計する区間がずれて山の高さが震える
fn deck_columns(d: &DeckView, band: usize, g: Geo) -> Vec<(i64, f64, f32)> {
    if g.w <= 0.0 {
        return vec![];
    }
    let per = deck_col_frames(d, g);
    let (a, b) = (deck_frame(d, 0.0, g), deck_frame(d, g.w, g));
    let last = (d.wave.total_frames as f64 / per).ceil() as i64;
    let k0 = ((a.min(b) / per).floor() as i64).max(0);
    let k1 = ((a.max(b) / per).ceil() as i64).min(last);
    (k0..k1)
        .map(|k| {
            let f = k as f64 * per;
            let x = deck_x(d, f + per / 2.0, g);
            (k, x, d.wave.peak(f, f + per)[band])
        })
        .collect()
}

/// 拡大波形 (band 0 = 全体, 1 = 低域)
fn deck_envelope(d: &DeckView, band: usize, g: Geo) -> BezPath {
    let cols = deck_columns(d, band, g);
    let (Some(first), Some(last)) = (cols.first(), cols.last()) else {
        return envelope(&[], 0.0, 0.0, g.h);
    };
    let per = deck_col_frames(d, g);
    let edge = |k: i64| deck_x(d, k as f64 * per, g);
    let pts: Vec<_> = cols.iter().map(|c| (c.1, c.2)).collect();
    envelope(&pts, edge(first.0), edge(last.0 + 1), g.h)
}

/// 拡大波形の可視範囲にある位置 (曲のフレーム → 横位置)
fn visible(d: &DeckView, frames: &[u64], g: Geo) -> impl Iterator<Item = (u64, f64)> {
    let (a, b) = (deck_frame(d, 0.0, g), deck_frame(d, g.w, g));
    let (lo, hi) = (a.min(b), a.max(b));
    let i0 = frames.partition_point(|&f| (f as f64) < lo);
    frames[i0..]
        .iter()
        .take_while(move |&&f| f as f64 <= hi)
        .map(move |&f| (f, deck_x(d, f as f64, g).round()))
}

/// 縦線 (セクション)
fn deck_lines(d: &DeckView, frames: &[u64], g: Geo) -> BezPath {
    let mut p = BezPath::new();
    for (_, x) in visible(d, frames, g) {
        p.move_to((x + 0.5, 0.0));
        p.line_to((x + 0.5, g.h));
    }
    p
}

/// ビートグリッド: 小節頭は全高の線、それ以外の拍は上下の短い目盛り。
/// path の数が描画の固定費に効くので 1 本の塗りにまとめる
fn deck_grid(d: &DeckView, g: Geo) -> BezPath {
    let tick = (g.h * 0.12).clamp(4.0, 12.0);
    let mut p = BezPath::new();
    let mut rect = |x: f64, y0: f64, y1: f64| {
        p.move_to((x, y0));
        p.line_to((x + 1.0, y0));
        p.line_to((x + 1.0, y1));
        p.line_to((x, y1));
        p.close_path();
    };
    for (f, x) in visible(d, &d.wave.beats, g) {
        if d.wave.bars.binary_search(&f).is_ok() {
            rect(x, 0.0, g.h);
        } else {
            rect(x, 0.0, tick);
            rect(x, g.h - tick, g.h);
        }
    }
    p
}

/// 縦線 1 本 (再生ヘッド、CUE。高さは拡大波形に合わせる)
fn vline(x: f64, h: f64) -> BezPath {
    let mut p = BezPath::new();
    p.move_to((x, 0.0));
    p.line_to((x, h));
    p
}

/// 全体波形の横位置 (幅 w)
fn over_x(wave: &Waveform, frame: f64, w: f64) -> f64 {
    (frame / wave.total_frames.max(1) as f64).clamp(0.0, 1.0) * w
}

/// 全体波形 (幅 w、高さ h)。1 px 1 列、ただし [`MAX_OVER_COLS`] 列まで
fn over_envelope(wave: &Waveform, w: f64, h: f64) -> BezPath {
    let n = (w.max(0.0) as usize).min(MAX_OVER_COLS);
    let per = wave.total_frames as f64 / n.max(1) as f64;
    let col = w / n.max(1) as f64;
    let cols: Vec<_> = (0..n)
        .map(|i| {
            let a = wave.peak(i as f64 * per, (i + 1) as f64 * per)[0];
            ((i as f64 + 0.5) * col, a)
        })
        .collect();
    envelope(&cols, 0.0, n as f64 * col, h)
}

/// 全体波形のセクション区切りと CUE 位置
fn over_lines(wave: &Waveform, frames: impl IntoIterator<Item = f64>, w: f64, h: f64) -> BezPath {
    let mut p = BezPath::new();
    for f in frames {
        let x = over_x(wave, f, w).round() + 0.5;
        p.move_to((x, 0.0));
        p.line_to((x, h));
    }
    p
}

/// エンジンの位置を時刻 `now` まで進める (一時停止中、スクラッチ / ロール中は進めない。最大 0.25 秒)
fn extrapolate(v: &engine::Viz, now: Instant, paused: bool) -> [Option<DeckView>; 2] {
    let dt = now.saturating_duration_since(v.at).as_secs_f64().min(0.25);
    v.decks.clone().map(|d| {
        d.map(|mut d| {
            if !paused && !d.jumpy {
                d.frame += dt * SR * d.speed;
            }
            d
        })
    })
}

/// つかんでいる間の表示: デッキ A を `frame` に置き、B (A の位置から決まる仮想位置) も同じだけ動かす
fn scrub_preview(decks: &mut [Option<DeckView>; 2], frame: f64) {
    let [Some(a), b] = decks else {
        return;
    };
    let d = frame - a.frame;
    a.frame = frame;
    if let Some(b) = b {
        b.frame += d * b.speed / a.speed.max(1e-3);
    }
}

/// 拡大波形の横 1 px あたりの曲のフレーム数
fn frames_per_px(d: &DeckView, g: Geo) -> f64 {
    g.secs() / g.w.max(1.0) * d.speed.max(1e-3) * SR
}

/// スペース + ドラッグで波形 A をつかんで動かす。右へ動かすと巻き戻し、左へ動かすと早送り (波形をつかむ向き)。
/// 移動量は拡大波形の縮尺のまま曲のフレームにし、エンジンへは波形の更新の周期ごとにまとめて送る
fn scrub_grab(s: Sigs, send: Send) -> impl Fn(&GrabEvent) {
    let pending = Rc::new(Cell::new(0.0f64));
    let scheduled = Rc::new(Cell::new(false));
    move |g: &GrabEvent| match g.phase {
        GrabPhase::Start => {
            let Some(d) = s.decks.with_untracked(|d| d[0].clone()) else {
                return;
            };
            if !s.space.get_untracked() {
                return;
            }
            if s.busy.get_untracked() {
                refuse(s);
                return;
            }
            s.scrub.set(Some((d.frame, 0.0)));
            send(Command::Grab);
        }
        GrabPhase::Move => {
            let Some((f0, off)) = s.scrub.get_untracked() else {
                return;
            };
            let per = s.decks.with_untracked(|d| {
                d[0].as_ref()
                    .map_or(0.0, |d| frames_per_px(d, s.geo[0].get_untracked()))
            });
            let max = (s.scrub_limit.get_untracked() - f0).max(-f0);
            let to = (off - g.delta.x as f64 * per).clamp(-f0, max);
            s.scrub.set(Some((f0, to)));
            pending.set(pending.get() + to - off);
            if !scheduled.replace(true) {
                let (pending, scheduled, send) = (pending.clone(), scheduled.clone(), send.clone());
                set_timeout(s.viz_rate.get_untracked().period(), move || {
                    scheduled.set(false);
                    let f = pending.take();
                    if f != 0.0 {
                        send(Command::ScrubBy(f));
                    }
                });
            }
        }
        GrabPhase::End | GrabPhase::Cancel => {
            if g.phase == GrabPhase::Cancel {
                // 窓のフォーカスが外れた: スペースを離したことも届かないことがある
                s.space.set(false);
            }
            if s.scrub.get_untracked().is_none() {
                return;
            }
            let f = pending.take();
            if f != 0.0 {
                send(Command::ScrubBy(f));
            }
            send(Command::Release);
            s.scrub.set(None);
        }
    }
}

/// つなぎ中などでシークを断ったことを少しの間出す
fn refuse(s: Sigs) {
    s.refused.set(true);
    set_timeout(Duration::from_millis(1500), move || s.refused.set(false));
}

/// 全体波形の横位置 (帯の幅に対する 0〜1) → 飛ぶ先 (曲のフレーム)。曲頭〜`limit` ([`Status::scrub_limit`]) に収める
fn seek_frame(frac: f64, total_frames: u64, limit: f64) -> f64 {
    (frac.clamp(0.0, 1.0) * total_frames as f64)
        .min(limit)
        .max(0.0)
}

/// Shift + クリックで全体波形 A の位置へ飛ぶ。つかんでいる間は何もしない。つなぎ中・スキップ待ちは断る
/// (エンジン側も同じ条件で無視する)。飛ぶのはエンジンの [`Command::SeekTo`] (約 30 ms のクロスフェード)
fn seek_click(s: Sigs, send: &Send, frac: f64) {
    let Some(total) = s
        .decks
        .with_untracked(|d| d[0].as_ref().map(|d| d.wave.total_frames))
    else {
        return;
    };
    if s.scrub.get_untracked().is_some() {
        return;
    }
    if s.busy.get_untracked() {
        refuse(s);
        return;
    }
    send(Command::SeekTo(seek_frame(
        frac,
        total,
        s.scrub_limit.get_untracked(),
    )));
}

/// 全体波形 A を包む枠: Shift + クリックで飛ぶ。Shift を押してポインタを乗せている間は、飛ぶ先に線を出す
/// (svg にはポインタのイベントが無いので div で包む)。位置は枠の幅に対する比 (物理 px どうしなので倍率に依らない)
fn seek_frame_box(s: Sigs, send: &Send, over: View) -> View {
    let send = send.clone();
    let frac = |e: &PointerEvent| (e.local.x / e.rect.width.max(1) as f32) as f64;
    div()
        .w_full()
        .flex_none()
        // 枠の上では文字を選択しない (Shift + クリックのシークで範囲選択が起きないように)
        .select_none()
        .child(over)
        .on_pointer_move(move |e| {
            set_if(s.shift, e.modifiers.shift);
            set_if(s.seek_hover, Some(frac(e)));
        })
        .on_hover(move |h| {
            if !h {
                set_if(s.seek_hover, None);
            }
        })
        .on_pointer_down(move |e| {
            if e.modifiers.shift && e.button == Some(PointerButton::Primary) {
                seek_click(s, &send, frac(e));
            }
        })
        .dyn_style(move |st| {
            if s.shift.get() && s.seek_hover.get().is_some() {
                st.cursor(CursorIcon::Pointer)
            } else {
                st
            }
        })
        .into_view()
}

/// 出力デバイスの選択肢。list_devices の "* 名前" (既定) / "  名前" から作る
fn device_options(list: &[String]) -> Vec<(Option<String>, String)> {
    let def = list
        .iter()
        .find_map(|d| d.strip_prefix("* "))
        .map_or(String::new(), |d| format!(" ({d})"));
    let mut v = vec![(None, format!("OS の既定{def}"))];
    v.extend(list.iter().map(|d| {
        let name = d.get(2..).unwrap_or(d).to_string();
        (Some(name.clone()), name)
    }));
    v
}

// ---------------------------------------------------------------------------
// signal
// ---------------------------------------------------------------------------

/// 値が変わったときだけ set する (signal は同じ値でも通知して再描画になる)
fn set_if<T: PartialEq + 'static>(s: Signal<T>, v: T) {
    if s.with_untracked(|o| *o != v) {
        s.set(v);
    }
}

#[derive(Clone, Copy)]
struct TrackSignals {
    title: Signal<String>,
    genre: Signal<String>,
    tempo: Signal<String>,
    meta: Signal<String>,
    place: Signal<String>,
    time: Signal<String>,
}

impl TrackSignals {
    fn new(empty: &str) -> TrackSignals {
        let v = TrackView::new(None, empty);
        TrackSignals {
            title: signal(v.title),
            genre: signal(v.genre),
            tempo: signal(v.tempo),
            meta: signal(v.meta),
            place: signal(v.place),
            time: signal(v.time),
        }
    }

    fn set(&self, v: TrackView) {
        set_if(self.title, v.title);
        set_if(self.genre, v.genre);
        set_if(self.tempo, v.tempo);
        set_if(self.meta, v.meta);
        set_if(self.place, v.place);
        set_if(self.time, v.time);
    }
}

/// エンジンの状態を映す signal 一式
#[derive(Clone, Copy)]
struct Sigs {
    /// 波形の更新の頻度 (設定)
    viz_rate: Signal<VizRate>,
    cur: TrackSignals,
    next: TrackSignals,
    /// 「次の曲」のカードの下端 ([`next_foot`])
    foot: Signal<(String, f32, bool)>,
    /// つなぎの状態 (small な構成の A のカードに出す)
    transition: Signal<(String, f32)>,
    paused: Signal<bool>,
    /// 完全停止中 ([`Command::Stop`])
    stopped: Signal<bool>,
    /// 次の曲がキューの譜面 (作り直せない)
    next_queued: Signal<bool>,
    /// 次の曲を作り直せる ([`Command::Regenerate`]。つなぎの最中・次の曲がキューの譜面・停止中・曲が無いときは不可)
    regen: Signal<bool>,
    queued: Signal<usize>,
    /// 出力先 ([`output_text`])
    output: Signal<String>,
    load: Signal<String>,
    error: Signal<Option<String>>,
    /// エンジンのエラーが無いときに下端の赤い行に出すもの (起動時のエラー、ジャンルの保存の失敗)
    note: Signal<Option<String>>,
    viz: Signal<bool>,
    /// peak L, peak R, rms L, rms R (0〜1)
    level: Signal<[f32; 4]>,
    /// デッキ A / B (補間した位置。描くたびに更新)
    decks: Signal<[Option<DeckView>; 2]>,
    /// デッキ A / B の曲の波形 (曲が変わったときだけ更新。全体波形用)
    waves: Signal<[Option<Arc<Waveform>>; 2]>,
    /// デッキ A / B の拡大波形の大きさ (窓の大きさで変わる)
    geo: [Signal<Geo>; 2],
    /// スキップを受け付けない (トランジション中、スキップの予定・次の曲待ちがある)
    busy: Signal<bool>,
    /// スペースキーを押している (押しながら波形 A をドラッグするとシーク)
    space: Signal<bool>,
    /// Shift キーを押している (押しながら全体波形 A をクリックすると、その位置へ飛ぶ)
    shift: Signal<bool>,
    /// 全体波形 A の上のポインタの横位置 (帯の幅に対する 0〜1)。外にあれば None
    seek_hover: Signal<Option<f64>>,
    /// 波形 A をつかんでいる: (つかんだときの表示位置, そこからの移動量)。どちらも曲のフレーム。
    /// つかんでいる間はこの位置を表示する (エンジンの位置は出力の遅延の分だけ遅れて届くので、手に合わせる)
    scrub: Signal<Option<(f64, f64)>>,
    /// つかんで動かせる位置の上限 (曲のフレーム)
    scrub_limit: Signal<f64>,
    /// つかもうとして断った (つなぎ中など)。少しの間メッセージを出す
    refused: Signal<bool>,
    /// 出力の遅延の見積もり (秒、[`Status::latency`])。ms 単位に丸めて持つ (表示用)
    latency: Signal<(f64, f64)>,
}

impl Sigs {
    fn new(viz: bool, viz_rate: VizRate) -> Sigs {
        Sigs {
            viz_rate: signal(viz_rate),
            cur: TrackSignals::new("(準備中)"),
            next: TrackSignals::new("(未定)"),
            foot: signal((String::new(), 0.0, false)),
            transition: signal((String::new(), 0.0)),
            paused: signal(false),
            stopped: signal(false),
            next_queued: signal(false),
            regen: signal(false),
            queued: signal(0),
            output: signal(String::new()),
            load: signal(String::new()),
            error: signal(None),
            note: signal(None),
            viz: signal(viz),
            level: signal([0.0; 4]),
            decks: signal([None, None]),
            waves: signal([None, None]),
            geo: [signal(Geo::default()), signal(Geo::default())],
            busy: signal(false),
            space: signal(false),
            shift: signal(false),
            seek_hover: signal(None),
            scrub: signal(None),
            scrub_limit: signal(0.0),
            refused: signal(false),
            latency: signal((0.0, 0.0)),
        }
    }

    fn update_text(&self, s: &Status) {
        let empty = if s.stopped {
            "停止中"
        } else {
            "(準備中)"
        };
        self.cur.set(TrackView::new(s.current.as_ref(), empty));
        // 次の曲がまだ無いとき: レンダリング中なら (譜面はできているので) 曲名とジャンル、それ以外は「未定」
        self.next.set(match (&s.next, &s.rendering) {
            _ if s.stopped => TrackView::new(None, "-"),
            (None, Some((t, g, _))) => TrackView {
                title: t.clone(),
                genre: crate::compose::genre_label(*g).into(),
                ..TrackView::default()
            },
            (n, _) => TrackView::new(n.as_ref(), "(未定)"),
        });
        set_if(self.foot, next_foot(s));
        set_if(
            self.transition,
            transition_text(s.transition.as_ref(), s.transitions, s.skip_waiting),
        );
        set_if(
            self.busy,
            s.skip_waiting || s.transition.is_some_and(|t| t.active || t.skip),
        );
        set_if(self.paused, s.paused);
        set_if(self.stopped, s.stopped);
        set_if(self.next_queued, s.next_queued);
        set_if(
            self.regen,
            !s.stopped
                && !s.next_queued
                && s.current.is_some()
                && s.transition.is_none_or(|t| !t.active),
        );
        set_if(self.queued, s.queued);
        set_if(
            self.latency,
            (
                (s.latency.0 * 1000.0).round() / 1000.0,
                (s.latency.1 * 1000.0).round() / 1000.0,
            ),
        );
        set_if(self.output, output_text(s));
        set_if(self.load, load_text(s));
        set_if(
            self.error,
            s.error.clone().or_else(|| self.note.get_untracked()),
        );
    }

    fn update_viz(&self, st: &Status) {
        set_if(
            self.level,
            [
                meter_unit(st.peak[0]),
                meter_unit(st.peak[1]),
                meter_unit(st.rms[0]),
                meter_unit(st.rms[1]),
            ],
        );
        let mut decks = st
            .viz
            .as_ref()
            .map_or([None, None], |v| extrapolate(v, Instant::now(), st.paused));
        set_if(self.scrub_limit, st.scrub_limit);
        if let Some((f0, off)) = self.scrub.get_untracked() {
            scrub_preview(&mut decks, f0 + off);
        }
        let waves = decks.each_ref().map(|d| d.as_ref().map(|d| d.wave.clone()));
        let same = self.waves.with_untracked(|o| {
            o.iter().zip(&waves).all(|(a, b)| match (a, b) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            })
        });
        if !same {
            self.waves.set(waves);
        }
        // 位置が動かないとき (一時停止中・停止中) は set しない。set すると同じ絵を更新のたびに描き直す
        let same = self.decks.with_untracked(|o| {
            o.iter().zip(&decks).all(|(a, b)| match (a, b) {
                (Some(a), Some(b)) => {
                    Arc::ptr_eq(&a.wave, &b.wave)
                        && (a.frame, a.speed, a.jumpy) == (b.frame, b.speed, b.jumpy)
                        && a.cues == b.cues
                }
                (a, b) => a.is_none() && b.is_none(),
            })
        });
        if !same {
            self.decks.set(decks);
        }
    }
}

/// 状態の取り込み。UI スレッドのタイマーで自分を張り直す
fn poll(status: Rc<dyn Fn() -> Status>, s: Sigs, tick: u32) {
    let viz = s.viz.get_untracked();
    let st = status();
    if viz {
        s.update_viz(&st);
    }
    let period = if viz {
        s.viz_rate.get_untracked().period()
    } else {
        TEXT_PERIOD
    };
    // テキストはどの周期でも約 4 Hz
    let text_every = (TEXT_PERIOD.as_millis() as f64 / period.as_millis() as f64).round() as u32;
    if tick.is_multiple_of(text_every) {
        s.update_text(&st);
    }
    set_timeout(period, move || poll(status, s, tick.wrapping_add(1)));
}

// ---------------------------------------------------------------------------
// レイアウト (窓の大きさによる切り替え)
// ---------------------------------------------------------------------------

/// 窓の大きさから決める画面の構成。AntiWebUI にメディアクエリは無いので、ページの `on_resized` で
/// 窓の大きさを受け取り、境目をまたいだときだけ変わるこの値を signal に入れて `dyn_style` で切り替える
#[derive(Debug, Clone, Copy, PartialEq)]
struct Layout {
    /// 幅が狭い: カードを縦に積む
    narrow: bool,
    /// 高さが低い: 次の曲・次の曲の操作・設定のカード、カードの見出し (波形とメーターのは残す) を隠す
    compact: bool,
    /// 横長の細い帯: 左に曲名と操作、右に可視化を並べる (compact の隠し方も含む)
    strip: bool,
    /// strip の左の列の幅
    side: f32,
    /// 設定のカード (楽曲・システム) を出す
    settings: bool,
    /// 開いている「波形とメーター」のカードを [`VIZ_MIN_H`] 以上にする (窓に収まるときだけ。[`viz_min_h`])
    viz_min: bool,
    /// 文字・余白・全体波形の高さの倍率 (大きい窓で 1.25)
    zoom: f32,
}

impl Layout {
    fn of(w: f32, h: f32) -> Layout {
        let strip = h < 320.0;
        let narrow = w < 720.0;
        let compact = !strip && h < 560.0;
        Layout {
            narrow,
            compact,
            strip,
            side: if w < 640.0 { 200.0 } else { 300.0 },
            settings: !strip && !compact && h >= settings_h(w),
            viz_min: !strip && !compact && h >= viz_min_h(w),
            zoom: if w >= 1400.0 && h >= 900.0 { 1.25 } else { 1.0 },
        }
    }

    /// 優先度の低いもの (見出し、次の曲のカード、設定) を隠す
    fn small(&self) -> bool {
        self.strip || self.compact
    }
}

/// 設定のカードを出す窓の高さ。下段の操作のカード 4 枚は、幅が足りないと 2 枚ずつ 2 段、
/// さらに狭いと 1 枚ずつ積む ([`CARD_BASIS`])。デッキのカード 2 枚は狭い窓 (narrow) で縦に積む。
/// ジャンルは 1 行 (「選ぶ…」とまとめの表示。トグルはダイアログ [`genre_dialog`] に出す) なので、ジャンルの数に依らない。
/// 「波形とメーター」のカードが [`VIZ_MIN_H`] 入る (テスト layout_follows_window_size)。
/// 入る高さの実測 (4 枚を同じ幅にし明るさをスライダーにした後): 幅 940 以上 541、720〜940 で 673、476〜720 で 802、476 未満 1050。
/// 文字の折り返しで変わる分の余裕を足してある
fn settings_h(w: f32) -> f32 {
    // ponytail: 段の数ごとの実測の高さ。カードの中身を変えたらテストで測り直す
    let (pair0, pair1) = (
        CARD_BASIS[0] + 8.0 + CARD_BASIS[1],
        CARD_BASIS[2] + 8.0 + CARD_BASIS[3],
    );
    if w < pair0 + 20.0 {
        // 操作のカードも 1 枚ずつ
        1070.0
    } else if w < 720.0 {
        820.0
    } else if w < pair0 + 8.0 + pair1 + 20.0 {
        // 操作のカードが 2 枚ずつ 2 段
        690.0
    } else {
        // 入るのは 541。その前に compact (560 未満) になる。既定の窓 960×560 はここ
        560.0
    }
}

/// 「波形とメーター」のカードを [`VIZ_MIN_H`] にしても下のカードが窓に収まる高さ (設定のカードを出さないとき。
/// 出すときは [`settings_h`] の方が高い)。A・B を縦に積む狭い窓は高く要る。足りなければ最小を付けず、波形を縮める
/// (テスト layout_follows_window_size)
fn viz_min_h(w: f32) -> f32 {
    // ponytail: 段の数ごとの実測の高さ (settings_h と同じく、カードの中身を変えたらテストで測り直す)
    // 実測: 476 未満 794、476〜720 で 670 (余裕を足す)
    if w < CARD_BASIS[0] + 8.0 + CARD_BASIS[1] + 20.0 {
        810.0
    } else if w < 720.0 {
        690.0
    } else {
        // compact (560 未満) より前に収まる (541)
        0.0
    }
}

/// 下段の操作のカードの基準の幅 (4 枚とも同じ)。2 枚組 (再生 + 次の曲、楽曲 + システム) ごとに
/// 折り返すので、4 枚 1 段 → 2 枚ずつ 2 段 → 1 枚ずつ と変わり、3 + 1 枚には並ばない。
/// 4 枚とも同じ幅に伸ばすので、中央の隙間は A・B のカードの隙間と同じ x に来る
const CARD_BASIS: [f32; 4] = [224.0; 4];

/// ジャンルを選ぶダイアログの幅の上限と、系統の見出しの幅
const DIALOG_MAX_W: f32 = 820.0;
const GROUP_W: f32 = 150.0;
thread_local! {
    /// いまの画面構成 ([`view`] で作る)。部品の関数から引数なしで読めるように置く
    static LAYOUT: std::cell::Cell<Option<Signal<Layout>>> = const { std::cell::Cell::new(None) };
}

/// いまの画面構成 (読んだ effect は構成が変わったときに走り直す)
fn layout() -> Layout {
    LAYOUT
        .with(|l| l.get())
        .map_or(Layout::of(DEFAULT_WINDOW.0, DEFAULT_WINDOW.1), |s| s.get())
}

/// `small` な構成では隠す
fn hide_if_small(s: Style) -> Style {
    if layout().small() { s.hidden() } else { s }
}

// ---------------------------------------------------------------------------
// 部品
// ---------------------------------------------------------------------------

/// 横向きの進行バー (アニメ無し)
fn hbar(v: impl Fn() -> f32 + 'static, color: impl Fn() -> Color + 'static, h: f32) -> Div {
    div()
        .w_full()
        .h(h)
        .rounded(h / 2.0)
        .dyn_style(|s| s.bg(pal().bar_bg))
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .dyn_style(move |s| s.bg(color()).w(pct(v().clamp(0.0, 1.0) * 100.0))),
        )
}

/// 1 行に収めるテキスト (はみ出しは切る)。大きい窓では [`Layout::zoom`] 倍
fn line(t: impl IntoTextSource, size: f32) -> Div {
    div()
        .min_w(0.0)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(size)
        .dyn_style(move |s| s.text_size(size * layout().zoom))
        .child(text(t))
}

fn muted(t: impl IntoTextSource) -> Div {
    line(t, 12.0).dyn_style(|s| s.text_color(theme().text_muted))
}

/// 折り返すテキスト (狭い窓でも切れない)。大きい窓では [`Layout::zoom`] 倍
fn wrap(t: impl IntoTextSource, size: f32) -> Div {
    div()
        .min_w(0.0)
        .text_size(size)
        .dyn_style(move |s| s.text_size(size * layout().zoom))
        .child(text(t))
}

/// 折り返す説明文
fn note(t: impl IntoTextSource) -> Div {
    wrap(t, 12.0).dyn_style(|s| s.text_color(theme().text_muted))
}

/// ジャンルのバッジ (曲が無いときは出さない)
fn genre_badge(g: Signal<String>) -> View {
    dyn_view(move || {
        let g = g.get();
        if g.is_empty() {
            return div();
        }
        // 説明のあるジャンルは、タグを押すと特徴の吹き出しが出る
        match genre_blurb(&g) {
            Some(b) => {
                // 押せると分かるように、マウスを乗せると明るくなる
                let hover = signal(false);
                let tag = div()
                    .child(badge(g))
                    .on_hover(move |h| hover.set(h))
                    .dyn_style(move |st| st.opacity(if hover.get() { 1.0 } else { 0.8 }));
                bubble_on(tag, b, false)
            }
            None => badge(g),
        }
    })
}

/// ジャンルの特徴の説明 (表示名で引く。タグを押すと出る)。説明文はジャンルの定義 (`GenreDef::blurb`) が持つ
fn genre_blurb(label: &str) -> Option<&'static str> {
    crate::compose::genres()
        .iter()
        .find(|d| d.label == label)
        .map(|d| d.blurb)
        .filter(|b| !b.is_empty())
}

// ---------------------------------------------------------------------------
// アイコンと「?」の説明
// ---------------------------------------------------------------------------

use anti_webui_symbols_outlined::{self as icons, Symbol};

/// アイコンのフォントを登録して family を返す (フォントはアイコンごとに 1 つ。登録は 1 回だけ)
fn icon_family(s: &'static Symbol) -> &'static str {
    thread_local! {
        static DONE: std::cell::RefCell<std::collections::HashSet<usize>> = Default::default();
    }
    if DONE.with(|d| d.borrow_mut().insert(s.font.as_ptr() as usize)) {
        register_font_as(s.font, s.family).expect("アイコンのフォント");
    }
    s.family
}

/// アイコンの 1 文字 (ボタンの文字にする。family は [`icon_family`] を付ける)
fn icon_char(s: &'static Symbol) -> String {
    s.ch.to_string()
}

/// アイコンだけのボタンの見た目 (文字の代わりにアイコンを大きめに)。`name` は読み上げ用の名前
fn icon_look(b: Div, s: &'static Symbol, name: &'static str) -> Div {
    b.font_family(icon_family(s))
        .text_size(20.0)
        .line_height(LineHeight::Relative(1.0))
        .px(9.0)
        .access(move |a| a.label(name))
}

/// 文字の前に置く小さいアイコン
fn small_icon(s: &'static Symbol) -> Div {
    div()
        .size(16.0)
        .flex_none()
        .font_family(icon_family(s))
        .text_size(16.0)
        .line_height(LineHeight::Relative(1.0))
        .font_weight(FontWeight::NORMAL)
        .select_none()
        .child(icon_char(s))
}

/// アイコン + 文字のボタン (標準のボタンは文字を先に入れるので、並びを逆にしてアイコンを前に出す)
fn icon_button(s: &'static Symbol, label: &'static str) -> Div {
    button(label).child(small_icon(s)).flex_row_reverse()
}

thread_local! {
    /// 開いている「?」の説明の番号 (0 = どれも開いていない)。同時に開くのは 1 つ ([`view`] で作る)
    static HELP_OPEN: Cell<Option<Signal<u32>>> = const { Cell::new(None) };
    static HELP_NEXT: Cell<u32> = const { Cell::new(1) };
}

/// 「?」のボタン。押すと説明の吹き出しを出し、もう一度押すか外側を押すと閉じる (乗せるだけでは開かない)。
/// 吹き出しはボタンの下 (`above` なら上) に出す。拡大波形より下のカードは下に出せば波形に重ならない
fn help(body: &'static str, above: bool) -> Div {
    let q = icons::QUESTION_MARK;
    bubble_on(
        quiet_button(icon_char(q))
            .font_family(icon_family(q))
            .text_size(14.0)
            .line_height(LineHeight::Relative(1.0))
            .px(3.0)
            .py(1.0)
            .flex_none()
            .access(|a| a.label("説明")),
        body,
        above,
    )
}

/// `trigger` を押すと説明の吹き出しが出るようにする (「?」とジャンルのタグ)
fn bubble_on(trigger: Div, body: &'static str, above: bool) -> Div {
    let open = HELP_OPEN.with(|h| h.get()).unwrap_or_else(|| signal(0));
    let id = HELP_NEXT.with(|n| n.replace(n.get() + 1));
    // 吹き出しはメニューと同じ種類 (PopupKind::Menu): 開いている間の押下は外側なら閉じるだけで、下の部品には届かない
    let bubble = move || {
        popup()
            .placement(if above {
                Placement::AboveStart
            } else {
                Placement::BelowStart
            })
            .gap(4)
            .on_dismiss(move || {
                if open.get_untracked() == id {
                    open.set(0);
                }
            })
            .child(
                div()
                    .max_w(280.0)
                    .px(10.0)
                    .py(6.0)
                    .rounded(6.0)
                    .text_size(12.0)
                    .font_weight(FontWeight::NORMAL)
                    .dyn_style(|st| st.bg(theme().tooltip).text_color(theme().on_tooltip))
                    .flex_col()
                    // 本文の "\n" で行を分ける。"---" だけの行は区切りの線 (別のボタンの説明の前)
                    .children(body.split('\n').map(|l| {
                        if l == "---" {
                            div()
                                .h(1.0)
                                .dyn_style(|st| st.bg(theme().on_tooltip).opacity(0.35))
                        } else {
                            div().child(text(l))
                        }
                    }))
                    .gap(3.0),
            )
    };
    trigger
        .on_click(move |_| {
            if open.get_untracked() == id {
                open.set(0);
            } else {
                // 開くのは押下の処理が終わってから (押下の途中で開くと、その押下を外側の押下として受けて閉じることがある)
                set_timeout(Duration::ZERO, move || open.set(id));
            }
        })
        .child(show(move || open.get() == id, bubble))
}

/// 見出しの右に「?」を付けたカード。見出しは small な構成では隠し、余白も詰める
fn section_help(title: &str, body: &'static str) -> Div {
    let head = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(4.0)
        .dyn_style(hide_if_small)
        .child(
            div()
                .text_size(11.0)
                .font_weight(FontWeight::SEMIBOLD)
                .dyn_style(|s| {
                    s.text_size(11.0 * layout().zoom)
                        .text_color(theme().text_muted)
                })
                .child(text(title.to_string())),
        );
    let head = head.child(help(body, false));
    card()
        .gap(6.0)
        .p(10.0)
        .min_w(0.0)
        .dyn_style(|s| {
            let l = layout();
            let p = if l.small() { 8.0 } else { 10.0 * l.zoom };
            s.p(p).gap(6.0 * l.zoom)
        })
        .child(head)
}

/// L/R の縦メーター。外側が peak (暗い色)、内側が RMS (明るい色)。高さは並ぶ波形に合わせて伸びる
fn meter(level: Signal<[f32; 4]>, ch: usize) -> Div {
    div()
        .w(10.0)
        .dyn_style(|s| s.bg(pal().bar_bg))
        .flex()
        .flex_col()
        .justify_end()
        .child(
            div()
                .w_full()
                .dyn_style(|s| s.bg(pal().meter_peak))
                .flex()
                .flex_col()
                .justify_end()
                .dyn_style(move |s| s.h(pct(level.get()[ch] * 100.0)))
                .child(div().w_full().dyn_style(move |s| {
                    let l = level.get();
                    s.bg(pal().meter_rms)
                        .h(pct((l[ch + 2] / l[ch].max(1e-6)).min(1.0) * 100.0))
                })),
        )
}

/// デッキ i の状態から作る path (デッキが無ければ空)
fn deck_path(s: Sigs, i: usize, f: fn(&DeckView, Geo) -> BezPath) -> svg::Shape {
    let geo = s.geo[i];
    svg::path(move || {
        let g = geo.get();
        s.decks
            .with(|d| d[i].as_ref().map_or_else(BezPath::new, |d| f(d, g)))
    })
}

/// 1 デッキ分: 拡大波形 (再生ヘッドは中央の固定線、波形が右から左へ流れる) と全体波形。
/// どちらも幅いっぱい、拡大波形は高さも余りに合わせて伸びる。大きさは on_resized で受け取り、
/// SVG の座標 (view_box 無し = 論理 px) をその大きさで作る
fn deck_panel(s: Sigs, i: usize, send: &Send) -> Div {
    // デッキ A の CUE (OUT / END) とデッキ B の CUE (IN) の色
    let color = move || pal().cue[i];
    let geo = s.geo[i];
    // CUE マーカー: 縦線 + ラベル。位置は transform だけで動かす
    let cue = move |k: usize, label: &'static str| {
        svg::group()
            .dyn_transform(move || {
                let g = geo.get();
                let x = s.decks.with(|d| {
                    d[i].as_ref()
                        .and_then(|d| d.cues.get(k).map(|c| deck_x(d, c.0, g)))
                        .filter(|x| (-40.0..g.w + 2.0).contains(x))
                        .unwrap_or(-100.0)
                });
                Transform::translation(x.round(), 0.0)
            })
            .child(
                svg::path(move || vline(0.0, geo.get().h))
                    .dyn_style(move |s| s.stroke(color()))
                    .stroke_width(2.0),
            )
            .child(svg::rect(1.0, 0.0, 26.0, 12.0).dyn_style(move |s| s.fill(color())))
            .child(
                svg::text(label)
                    .at(3.0, 10.0)
                    .text_size(9.0)
                    .font_weight(FontWeight::SEMIBOLD)
                    .dyn_style(|s| s.fill(pal().cue_text)),
            )
    };
    let cue_marks: Vec<_> = if i == 0 {
        vec![cue(0, "OUT"), cue(1, "END")]
    } else {
        vec![cue(0, "IN")]
    };
    let zoom = svg()
        .w_full()
        .flex_1()
        .min_h(16.0)
        .dyn_style(|s| s.bg(pal().wave_bg))
        .on_resized(move |w, h| {
            set_if(
                geo,
                Geo {
                    w: w as f64,
                    h: h as f64,
                },
            )
        })
        .child(
            deck_path(s, i, |d, g| deck_envelope(d, 0, g)).dyn_style(|s| s.fill(pal().wave_peak)),
        )
        .child(deck_path(s, i, |d, g| deck_envelope(d, 1, g)).dyn_style(|s| s.fill(pal().wave_low)))
        .child(deck_path(s, i, deck_grid).dyn_style(|s| s.fill(pal().wave_grid)))
        .child(
            deck_path(s, i, |d, g| deck_lines(d, &d.wave.sections, g))
                .dyn_style(|s| s.stroke(pal().wave_section))
                .stroke_width(2.0),
        )
        .children(cue_marks)
        .child(
            svg::path(move || {
                let g = geo.get();
                vline(g.w / 2.0, g.h)
            })
            .dyn_style(|s| s.stroke(pal().playhead))
            .stroke_width(2.0),
        )
        .child(
            svg::group()
                .dyn_transform(move || Transform::translation(0.0, geo.get().h))
                .child(
                    svg::text(if i == 0 { "A" } else { "B" })
                        .at(4.0, -4.0)
                        .text_size(11.0)
                        .font_weight(FontWeight::SEMIBOLD)
                        .dyn_style(|s| s.fill(pal().wave_label)),
                ),
        )
        .child(
            // つかめないときの案内 (デッキ A だけ)
            svg::group()
                .dyn_transform(move || {
                    let g = geo.get();
                    Transform::translation((g.w / 2.0 + 12.0).round(), (g.h / 2.0 + 4.0).round())
                })
                .child(
                    svg::text(move || {
                        if i == 0 && s.refused.get() {
                            "つなぎ中・スキップ待ちはシークできません"
                        } else {
                            ""
                        }
                    })
                    .text_size(12.0)
                    .dyn_style(|s| s.fill(pal().wave_hint)),
                ),
        );
    let zoom = grab_frame(s, i, send, zoom.into_view());
    let over = deck_over(s, i, send);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(0.0)
        .gap(4.0)
        .child(zoom)
        .child(over)
}

/// 1 デッキ分の全体波形 (デッキ A だけ Shift で飛ぶ先の線つき)。スタックの大きさを抑えるため `deck_panel` から分けた
fn deck_over(s: Sigs, i: usize, send: &Send) -> View {
    let color = move || pal().cue[i];
    let geo = s.geo[i];
    // 全体波形の CUE 位置 (変わったときだけ描き直す)
    let cues = memo(move || {
        s.decks.with(|d| {
            d[i].as_ref()
                .map_or(vec![], |d| d.cues.iter().map(|c| c.0).collect::<Vec<f64>>())
        })
    });
    let over_h = move || OVER_H * layout().zoom as f64;
    // 全体波形の幅は拡大波形と同じ (同じ列に w_full で並ぶ)
    let ow = move || geo.get().w;
    let over = svg()
        .w_full()
        .h(OVER_H as f32)
        .dyn_style(move |st| st.h(over_h() as f32))
        .dyn_style(|s| s.bg(pal().wave_bg))
        .child(
            svg::path(move || {
                let (w, h) = (ow(), over_h());
                s.waves.with(|v| {
                    v[i].as_deref()
                        .map_or_else(BezPath::new, |v| over_envelope(v, w, h))
                })
            })
            .dyn_style(|s| s.fill(pal().overview)),
        )
        .child(
            svg::path(move || {
                let (w, h) = (ow(), over_h());
                s.waves.with(|v| {
                    v[i].as_deref().map_or_else(BezPath::new, |v| {
                        over_lines(v, v.sections.iter().map(|&f| f as f64), w, h)
                    })
                })
            })
            .dyn_style(|s| s.stroke(pal().wave_section))
            .stroke_width(1.0),
        )
        .child(
            svg::path(move || {
                let (w, h) = (ow(), over_h());
                cues.with(|c| {
                    s.waves.with_untracked(|v| {
                        v[i].as_deref()
                            .map_or_else(BezPath::new, |v| over_lines(v, c.iter().copied(), w, h))
                    })
                })
            })
            .dyn_style(move |s| s.stroke(color()))
            .stroke_width(2.0),
        )
        .child(
            // 現在位置 (transform だけで動かす)
            svg::group()
                .dyn_transform(move || {
                    let w = ow();
                    let x = s
                        .decks
                        .with(|d| d[i].as_ref().map_or(-10.0, |d| over_x(&d.wave, d.frame, w)));
                    Transform::translation(x.round(), 0.0)
                })
                .child(
                    svg::path(move || vline(0.5, over_h()))
                        .dyn_style(|s| s.stroke(pal().playhead))
                        .stroke_width(2.0),
                ),
        );
    if i == 0 {
        // Shift を押してポインタを乗せている間: 飛ぶ先 (上限で止めた位置) の線
        let over = over.child(
            svg::path(move || {
                let (w, h) = (ow(), over_h());
                let Some(f) = s.seek_hover.get().filter(|_| s.shift.get()) else {
                    return BezPath::new();
                };
                let lim = s.scrub_limit.get();
                s.waves.with(|v| {
                    v[0].as_deref().map_or_else(BezPath::new, |v| {
                        let x = over_x(v, seek_frame(f, v.total_frames, lim), w);
                        vline(x.round() + 0.5, h)
                    })
                })
            })
            .dyn_style(|s| s.stroke(pal().seek_hover))
            .stroke_width(2.0),
        );
        seek_frame_box(s, send, over.into_view())
    } else {
        over.into_view()
    }
}

/// 拡大波形をつかむ枠 (svg にはドラッグのイベントが無いので div で包む)。つかめるのはデッキ A だけ
fn grab_frame(s: Sigs, i: usize, send: &Send, zoom: View) -> View {
    let frame = div()
        .flex()
        .flex_col()
        .w_full()
        .flex_1()
        .min_h(16.0)
        .child(zoom);
    if i != 0 {
        return frame.into_view();
    }
    frame
        .grab_threshold(0.0)
        .on_grab(scrub_grab(s, send.clone()))
        .dyn_style(move |st| {
            if s.space.get() {
                st.cursor(CursorIcon::Grab)
            } else {
                st
            }
        })
        .into_view()
}

/// メーター + 2 デッキ。余った高さはすべて波形とメーターが使う
fn viz_panel(s: Sigs, send: &Send) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(0.0)
        .gap(6.0)
        .dyn_style(move |st| if s.viz.get() { st } else { st.hidden() })
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h(0.0)
                .gap(4.0)
                .items_stretch()
                .child(meter(s.level, 0))
                .child(meter(s.level, 1))
                .child(div().w(6.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(0.0)
                        .min_h(0.0)
                        .gap(8.0)
                        .dyn_style(|st| st.gap(if layout().small() { 4.0 } else { 8.0 }))
                        .child(deck_panel(s, 0, send))
                        .child(deck_panel(s, 1, send)),
                ),
        )
}

// ---------------------------------------------------------------------------
// 画面
// ---------------------------------------------------------------------------

/// 画面の初期値
pub struct ViewOptions {
    pub viz: bool,
    pub volume: f32,
    /// ミュートで起動する
    pub mute: bool,
    pub device: Option<String>,
    /// 固定するトランジションの種類 (None = 自動)
    pub transition: Option<TransitionKind>,
    /// 起動時のエラー (エンジンのエラーが無いときに表示する)
    pub startup_error: Option<String>,
    /// 起動時の明るさの設定 (None = おまかせ)
    pub mood: Option<i8>,
    /// 表示の遅れの微調整 (秒、[`Config::display_offset`])
    pub display_offset: f64,
    /// 起動時のジャンルの ON/OFF
    pub genres: GenreToggles,
    /// ジャンルのプリセット (と前回の選択) と、その保存先 ([`crate::genre_prefs`])。None なら保存しない
    pub genre_prefs: GenrePrefs,
    pub genre_file: Option<std::path::PathBuf>,
    /// 再開用の状態ファイル ([`crate::resume`])。Some なら数秒ごとに書く
    pub state_file: Option<std::path::PathBuf>,
    /// テーマの選び方と、画面の設定の保存先 ([`crate::theme`])。None なら保存しない
    pub theme: ThemeMode,
    /// 波形とメーターの更新の頻度 (保存先はテーマと同じ)
    pub viz_rate: VizRate,
    pub settings_file: Option<std::path::PathBuf>,
}

/// 再開用の状態ファイルを書く間隔
const STATE_EVERY: Duration = Duration::from_secs(2);

/// エンジンの状態と音量 → 再開用の状態
fn resume_state(st: &Status, volume: f32, mute: bool) -> crate::resume::ResumeState {
    crate::resume::ResumeState {
        volume,
        mute,
        score: st.current_score.clone(),
        title: st
            .current
            .as_ref()
            .map_or(String::new(), |c| c.title.clone()),
        position: st.current.as_ref().map_or(0.0, |c| c.position),
        transition: st.forced_transition.map(|k| k.name().to_string()),
        // 全部 ON は空 (= 全ジャンル。後でジャンルが増えてもそれも入る)
        genres: if st.genres.len() == crate::compose::genres().len() {
            vec![]
        } else {
            st.genres.clone()
        },
        mood: st.mood,
        playing: !st.paused && !st.stopped,
    }
}

/// コマンドの送信口 (エンジンが止まっていても UI は落とさない)
type Send = Rc<dyn Fn(Command)>;

/// 画面全体。`tx` にコマンドを送り、`status` で状態を読む。`devices` は出力デバイスの列挙。
/// Div は 1 つ数 KB あるので、カードごとに関数を分けてスタックを小さく保つ。
///
/// レスポンシブ: ページの on_resized で窓の大きさを受け取り [`Layout`] を決める。構成が変わっても
/// 部品は作り直さず (音量やジャンルの状態を保つ)、`dyn_style` で並びの向き・表示・大きさだけを変える
fn view(
    tx: Sender<Command>,
    status: impl Fn() -> Status + 'static,
    devices: fn() -> Result<Vec<String>, String>,
    opts: ViewOptions,
) -> Div {
    let s = Sigs::new(opts.viz, opts.viz_rate);
    let vol = Volume {
        level: signal(opts.volume),
        mute: signal(opts.mute),
    };
    let lay = signal(Layout::of(DEFAULT_WINDOW.0, DEFAULT_WINDOW.1));
    LAYOUT.with(|l| l.set(Some(lay)));
    HELP_OPEN.with(|h| h.set(Some(signal(0))));
    let send: Send = Rc::new(move |c| {
        let _ = tx.send(c);
    });
    if opts.viz {
        send(Command::SetVisualizer(true));
    }
    if opts.mute {
        vol.send(&send);
    }
    let status: Rc<dyn Fn() -> Status> = match opts.state_file {
        Some(path) => {
            // 状態を取り込むたびに、前回書いてから STATE_EVERY 以上たっていれば状態ファイルを書く
            let last = Cell::new(Instant::now() - STATE_EVERY);
            Rc::new(move || {
                let st = status();
                // 曲が鳴り出すまでは書かない (再開した曲の描画中に終わっても、前回の状態を残す)。
                // 停止中は曲なし・止まった状態として書く (再開しても新しい曲で止まったまま)
                if (st.current.is_some() || st.stopped) && last.get().elapsed() >= STATE_EVERY {
                    last.set(Instant::now());
                    let rs = resume_state(&st, vol.level.get_untracked(), vol.mute.get_untracked());
                    // ponytail: 書けなくても再生は止めない (再開できないだけ)。警告は出さない
                    let _ = crate::resume::write(&path, &rs);
                }
                st
            })
        }
        None => Rc::new(status),
    };
    s.note.set(opts.startup_error);
    poll(status, s, 0);
    // キー入力はフォーカスのある要素から親へ伝わる (無ければ窓の根だけ)。スペースを常に受けるため、
    // ページをフォーカスできるようにして最初にフォーカスする (どこを押してもページか中の部品にフォーカスが来る)
    let page_ref = node_ref();
    set_timeout(Duration::ZERO, move || page_ref.focus());
    let send_m = send.clone();
    let genres = GenreSel {
        on: signal(opts.genres),
        prefs: signal(opts.genre_prefs),
        mood: signal(opts.mood),
        send: send.clone(),
        file: opts.genre_file.map(Rc::new),
        note: s.note,
        warned: Rc::default(),
        open: signal(false),
    };
    let sys = SysSettings {
        devices,
        device: signal(opts.device),
        offset_ms: signal((opts.display_offset * 1000.0) as f32),
        open: signal(false),
        theme: signal(opts.theme),
        settings_file: signal(opts.settings_file),
    };
    follow_system_theme(sys.theme, Default::default());
    // 起動時の選択 (--genre・--resume で前回の選択と違うことがある) も前回の選択として書いておく
    let now = genre_prefs::ids(&genres.on.get_untracked());
    if genres.prefs.with_untracked(|p| p.last != now) {
        genres.prefs.update(|p| p.last = now);
        genres.save();
    }
    page()
        .node_ref(page_ref)
        .focusable()
        .flex()
        .flex_col()
        .gap(8.0)
        .p(10.0)
        .min_w(MIN_WINDOW.0)
        .min_h(MIN_WINDOW.1)
        .overflow_hidden()
        .on_resized(move |w, h| set_if(lay, Layout::of(w, h)))
        // スペースは「押しながら波形をドラッグ」に使う。フォーカスのあるボタンを押す既定の動きは止める
        .on_key_down(move |e| {
            // Shift は全体波形 A のクリックで飛ぶ操作の表示用 (押している間、ポインタの位置に線を出す)
            set_if(
                s.shift,
                e.modifiers.shift || matches!(e.key, Key::Named(NamedKey::Shift)),
            );
            if matches!(e.key, Key::Named(NamedKey::Space)) {
                e.prevent_default();
                set_if(s.space, true);
            } else if e.key.is_char('m')
                && !e.repeat
                && !(e.modifiers.ctrl || e.modifiers.alt || e.modifiers.logo)
            {
                // M でミュートの切り替え (⌘M などのショートカットには反応しない)
                vol.toggle(&send_m);
            }
        })
        .on_key_up(move |e| {
            set_if(
                s.shift,
                e.modifiers.shift && !matches!(e.key, Key::Named(NamedKey::Shift)),
            );
            if matches!(e.key, Key::Named(NamedKey::Space)) {
                set_if(s.space, false);
            }
        })
        .dyn_style(|st| {
            let l = layout();
            let g = if l.small() { 6.0 } else { 8.0 * l.zoom };
            st.gap(g).p(g + 2.0)
        })
        .child(
            // 上段の可視化と、その下のカード。帯では左にカード、右に可視化
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(0.0)
                .gap(8.0)
                .dyn_style(|st| {
                    let l = layout();
                    let st = st.gap(if l.small() { 6.0 } else { 8.0 * l.zoom });
                    if l.strip { st.flex_row_reverse() } else { st }
                })
                .child(viz_card(s, &send))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .min_w(0.0)
                        .gap(8.0)
                        .dyn_style(|st| {
                            let l = layout();
                            let st = st.gap(if l.small() { 6.0 } else { 8.0 * l.zoom });
                            if l.strip { st.w(l.side) } else { st }
                        })
                        .child(decks_row(s))
                        .child(controls_row(s, &send, vol, opts.transition, &genres, sys)),
                ),
        )
        .child(footer(s))
        // ダイアログは設定のカードの外に置く (カードを隠す窓の大きさになっても閉じない)
        .child(genre_dialog(genres))
        .child(settings_dialog(s, &send, sys))
}

/// 中段: A (再生中) と B (次の曲) のカード。狭い窓では縦に積む。small な構成では B を隠す
fn decks_row(s: Sigs) -> View {
    div()
        .flex()
        .flex_row()
        .gap(8.0)
        .flex_none()
        .dyn_style(|st| {
            let l = layout();
            let st = st.gap(8.0 * l.zoom);
            if l.narrow || l.strip {
                st.flex_col()
            } else {
                st
            }
        })
        .child(now_card(s))
        .child(next_card(s))
        .into_view()
}

/// 下段: 再生 / 次の曲の操作 / 楽曲の設定 / システムの設定。2 枚組ごとに折り返す ([`CARD_BASIS`])。
/// 設定の 2 枚は [`Layout::settings`] のときだけ出す
fn controls_row(
    s: Sigs,
    send: &Send,
    vol: Volume,
    transition: Option<TransitionKind>,
    g: &GenreSel,
    sys: SysSettings,
) -> View {
    let pair = |a: View, b: View, basis: f32| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(8.0)
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(basis)
            .min_w(0.0)
            .child(a)
            .child(b)
    };
    // 帯では縦に積む (基準の幅は縦の向きでは高さになってしまうので外す)
    // 中身の幅に依らず同じ幅にする (min_w 0)
    let card = |c: Div, i: usize| {
        c.flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(CARD_BASIS[i])
            .min_w(0.0)
            .dyn_style(|st| {
                if layout().strip {
                    st.flex_basis(Length::Auto)
                } else {
                    st
                }
            })
            .into_view()
    };
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(8.0)
        .flex_none()
        .dyn_style(|st| {
            let l = layout();
            let st = st.gap(8.0 * l.zoom);
            // 折り返す列は中身の幅に広がるので、帯では折り返さない
            if l.strip {
                st.flex_col().flex_nowrap()
            } else {
                st
            }
        })
        .child(
            pair(
                card(play_card(s, send, vol), 0),
                card(next_ops_card(s, send, transition), 1),
                CARD_BASIS[0] + 8.0 + CARD_BASIS[1],
            )
            .dyn_style(|st| {
                if layout().strip {
                    st.flex_col().flex_nowrap().flex_basis(Length::Auto)
                } else {
                    st
                }
            }),
        )
        .child(
            pair(
                card(genre_card(s, send, g), 2),
                card(system_card(s, sys), 3),
                CARD_BASIS[2] + 8.0 + CARD_BASIS[3],
            )
            .dyn_style(|st| if layout().settings { st } else { st.hidden() }),
        )
        .into_view()
}

/// A: 再生中の曲。つなぎの状態は「次の曲」のカードの下端に出す (small な構成では次の曲のカードを隠すので、こちらに 1 行)
fn now_card(s: Sigs) -> Div {
    section_help("再生中", "A: いま鳴っている曲")
        .flex_1()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(
                    // 大きさは「次の曲」の曲名と同じ
                    line(move || s.cur.title.get(), 15.0).font_weight(FontWeight::SEMIBOLD),
                )
                .child(genre_badge(s.cur.genre)),
        )
        .child(
            // 時間・小節・テンポ・調・明るさ
            muted(move || {
                let meta = s.cur.meta.get().replace(" · ", "・");
                join(join(s.cur.time.get(), "・", s.cur.tempo.get()), "・", meta)
            })
            .dyn_style(|st| if layout().strip { st.hidden() } else { st }),
        )
        // 曲の構成 (セクション) だけ。長ければ折り返す (右で切れないように)
        .child(
            wrap(move || s.cur.place.get(), 13.0)
                .dyn_style(|st| if layout().strip { st.hidden() } else { st }),
        )
        .child(
            muted(move || format!("つなぎ: {}", s.transition.with(|t| t.0.clone())))
                .dyn_style(|st| if layout().small() { st } else { st.hidden() }),
        )
}

/// 音量とミュート。ミュート中は音量 0 をエンジンに送り、スライダーの値 (`level`) は保つ。
/// フェードはエンジンの出力のゲインの均し (約 10 ms) がそのまま掛かる
#[derive(Clone, Copy)]
struct Volume {
    level: Signal<f32>,
    mute: Signal<bool>,
}

impl Volume {
    fn send(&self, send: &Send) {
        let v = if self.mute.get_untracked() {
            0.0
        } else {
            self.level.get_untracked()
        };
        send(Command::SetVolume(v));
    }

    fn toggle(&self, send: &Send) {
        self.mute.set(!self.mute.get_untracked());
        self.send(send);
    }
}

/// 再生: 停止・一時停止・スキップ、ミュート、音量
fn play_card(s: Sigs, send: &Send, vol: Volume) -> Div {
    let volume = vol.level;
    let (send1, send2, send3, send5, send7) = (
        send.clone(),
        send.clone(),
        send.clone(),
        send.clone(),
        send.clone(),
    );
    // 完全停止 (停止中は押せない)
    let stop_all = icon_look(button(icon_char(icons::STOP)), icons::STOP, "停止")
        .flex_none()
        .disabled(move || s.stopped.get())
        .on_click(move |_| {
            s.stopped.set(true);
            s.paused.set(true);
            send7(Command::Stop);
        });
    // アイコンだけ (再生 / 一時停止)。アイコンごとにフォントが違うので family も切り替える
    let (play, stop) = (icons::PLAY_ARROW, icons::PAUSE);
    let pause = icon_look(
        primary_button(move || icon_char(if s.paused.get() { play } else { stop })),
        stop,
        "再生 / 一時停止",
    )
    .w(56.0)
    .dyn_style(move |st| st.font_family(icon_family(if s.paused.get() { play } else { stop })))
    .on_click(move |_| {
        // 停止中は再生 (新しい曲から始め直す)
        let p = !s.paused.get_untracked();
        s.paused.set(p);
        if !p {
            s.stopped.set(false);
        }
        send1(Command::SetPaused(p));
    });
    // トランジション中・スキップの予定があるとき・停止中は押せない (押しても無視される)
    let skip = icon_look(
        button(icon_char(icons::SKIP_NEXT)),
        icons::SKIP_NEXT,
        "スキップ",
    )
    .flex_none()
    .disabled(move || s.busy.get() || s.stopped.get())
    .on_click(move |_| send2(Command::Skip));
    let level = slider(
        Binding::new(
            move || volume.get(),
            move |v| {
                volume.set(v);
                vol.send(&send3);
            },
        ),
        0.0,
        1.0,
    )
    .flex_1()
    .min_w(0.0);
    // 音量の行の左端 (「音量」の見出しの代わり)。ミュート中は赤くして表記も変える。
    // 再生・つなぎ・レンダリングは続く (一時停止とは別)。表記が変わってもスライダーが動かないよう幅は固定
    let (on, off) = (icons::VOLUME_UP, icons::VOLUME_OFF);
    let mute = icon_look(
        toggle_button(
            Binding::new(move || vol.mute.get(), move |_| vol.toggle(&send5)),
            move || icon_char(if vol.mute.get() { off } else { on }),
        ),
        on,
        "ミュート",
    )
    .flex_none()
    .dyn_style(move |st| st.font_family(icon_family(if vol.mute.get() { off } else { on })))
    .dyn_style(move |st| {
        if vol.mute.get() {
            st.bg(theme().danger).text_color(theme().on_accent)
        } else {
            st
        }
    });
    section_help(
        "再生",
        "停止ボタン: 曲を止めて A・B を空にし、次の曲の作曲も止める (再生で新しい曲から)\n---\n一時停止ボタン: 曲も位置も止める\n---\nスキップボタン: 次の小節頭から次の曲へつなぐ (つなぎ中は押せない)\n---\nミュートボタン (M キー): 音だけを消す。再生・つなぎ・レンダリングは続く",
    )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(8.0)
                .child(stop_all)
                .child(pause)
                .child(skip),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(mute)
                .child(level)
                .child(
                    line(move || format!("{:.0}%", volume.get() * 100.0), 12.0)
                        .w(36.0)
                        .flex_none(),
                ),
        )
}

/// 次の曲の操作: 譜面を開く (キューの曲数)、次のつなぎの種類。small な構成では隠す
fn next_ops_card(s: Sigs, send: &Send, transition: Option<TransitionKind>) -> Div {
    let (send2, send4, send6) = (send.clone(), send.clone(), send.clone());
    // 次の曲を作り直す (アイコンだけ。つなぎの最中・次の曲がキューの譜面・停止中は押せない)
    let regen = icon_look(
        button(icon_char(icons::AUTORENEW)),
        icons::AUTORENEW,
        "次の曲を作り直す",
    )
    .flex_none()
    .disabled(move || !s.regen.get())
    .on_click(move |_| send2(Command::Regenerate));
    let open = icon_button(icons::FOLDER_OPEN, "譜面を開く…")
        .flex_none()
        .on_click(move |_| {
            // UI スレッドで同期ダイアログ (開いている間も再生は別スレッドで続く)
            let picked = rfd::FileDialog::new()
                .set_title("再生キューに積む譜面")
                .add_filter("譜面 (YAML)", &["yaml", "yml"])
                .pick_files();
            for p in picked.into_iter().flatten() {
                send4(Command::Enqueue(p));
            }
        });
    let transition = signal(transition);
    let mut kinds = vec![(None, "自動".to_string())];
    kinds.extend(TransitionKind::registered().map(|k| (Some(k), k.label().to_string())));
    let pick = select(
        Binding::new(
            move || transition.get(),
            move |k| {
                transition.set(k);
                send6(Command::SetTransition(k));
            },
        ),
        kinds,
    )
    .flex_1()
    .min_w(0.0)
    .max_w(180.0)
    .text_size(12.0)
    .whitespace_nowrap()
    .overflow_hidden();
    // つなぎ方の説明は見出しの「?」に入れる (4 枚を同じ幅にしたカードで、選択肢 (フィルタースイープ) が入る幅を残す)
    section_help(
        "次の曲の操作",
        "作り直すボタン: 次の曲を捨てて、別の曲・ジャンルを選び直す\n・つなぎの最中は押せない\n・次の曲がキューの譜面のときは押せない\n---\n譜面を開くボタン: YAML の譜面をキューに積み、作曲より先に流す (停止してもキューは残る)\n---\nつなぎ方: つなぎの種類を固定する\n・自動: 毎回ランダム\n・テンポが離れているなど合わないときは、別の種類に代わる",
    )
        .dyn_style(hide_if_small)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(regen)
                .child(open),
        )
        .child(muted(move || {
            let q = s.queued.get();
            if s.next_queued.get() {
                format!("キュー {q} 曲 · 次の曲はキューの譜面")
            } else {
                format!("キュー {q} 曲")
            }
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(line("つなぎ方", 12.0).flex_none())
                .child(pick),
        )
}

/// B: 次の曲。下端の行とゲージは、レンダリング中 (紫) とつなぎの予定・最中 (橙) で差し替える ([`next_foot`])。
/// 下端はカードの下に揃える (A のカードと同じ高さに伸びる)
fn next_card(s: Sigs) -> Div {
    section_help("次の曲", "B: 次に流す曲")
        .flex_1()
        .dyn_style(hide_if_small)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(line(move || s.next.title.get(), 15.0).font_weight(FontWeight::SEMIBOLD))
                .child(genre_badge(s.next.genre)),
        )
        .child(muted(move || {
            join(s.next.tempo.get(), " · ", s.next.meta.get())
        }))
        .child(div().flex_1())
        .child(muted(move || s.foot.with(|f| f.0.clone())))
        .child(hbar(
            move || s.foot.with(|f| f.1),
            move || {
                if s.foot.with(|f| f.2) {
                    pal().next_compose
                } else {
                    pal().next_render
                }
            },
            4.0,
        ))
}

/// 開いているときの「波形とメーター」のカードの最小の高さ (見出しを含む)。窓に収まらないときは付けない ([`Layout::viz_min`])
const VIZ_MIN_H: f32 = 240.0;

/// 上段の「波形とメーター」。見出し (左の三角と題) を押すと中身を畳む / 開く。畳んでいる間は描画も
/// エンジン側のデッキ位置の記録も止める (`--no-viz` は畳んだ状態で始まる)。見出しは small な構成でも出す (畳む口なので)
fn viz_card(s: Sigs, send: &Send) -> View {
    let send1 = send.clone();
    let (open, closed) = (icons::ARROW_DROP_DOWN, icons::ARROW_RIGHT);
    let arrow = move || if s.viz.get() { open } else { closed };
    // 題と三角を 1 つのボタンに (「?」はその外なので押しても畳まない)
    let fold = quiet_button("波形とメーター")
        .flex_row_reverse()
        .gap(2.0)
        .pl(0.0)
        .pr(4.0)
        .py(0.0)
        .text_size(11.0)
        .font_weight(FontWeight::SEMIBOLD)
        .dyn_style(|st| {
            st.text_size(11.0 * layout().zoom)
                .text_color(theme().text_muted)
        })
        .child(
            div()
                .size(16.0)
                .flex_none()
                .text_size(16.0)
                .line_height(LineHeight::Relative(1.0))
                .select_none()
                .font_family(icon_family(open))
                .dyn_style(move |st| st.font_family(icon_family(arrow())))
                .child(text(move || icon_char(arrow()))),
        )
        .on_click(move |_| {
            let on = !s.viz.get_untracked();
            s.viz.set(on);
            send1(Command::SetVisualizer(on));
        });
    icon_family(closed);
    let head = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(4.0)
        .flex_none()
        .child(fold)
        .child(help(
            "・上が A (再生中)、下が B (次の曲)\n・中央の白線: 再生ヘッド\n・B は、A の OUT と同時に IN が中央に来る位置で流れる\n---\nメーター\n・暗: peak\n・明: RMS (-60〜0 dB)\n---\n波形\n・青: 全体\n・橙: 低域\n・上下の目盛り: 拍\n・白線: 小節\n・黄: セクション\n---\n操作\n・スペース + ドラッグ: A を前後に動かす\n・Shift + クリック: A の全体波形の位置へ飛ぶ",
            true,
        ));
    card()
        .gap(6.0)
        .p(10.0)
        .min_w(0.0)
        .min_h(0.0)
        .dyn_style(move |st| {
            let l = layout();
            let p = if l.small() { 8.0 } else { 10.0 * l.zoom };
            let st = st.p(p).gap(6.0 * l.zoom);
            // 開いていれば余った高さ (帯では幅) を全部使う
            match (s.viz.get(), l.viz_min) {
                (true, true) => st.flex_1().min_h(VIZ_MIN_H),
                (true, false) => st.flex_1(),
                _ => st,
            }
        })
        .child(head)
        .child(viz_panel(s, send))
        .into_view()
}

/// ジャンルの選択とプリセット (部品が共有する状態)。選択を変えるたびにエンジンへ送り、ファイルに書く
#[derive(Clone)]
struct GenreSel {
    on: Signal<GenreToggles>,
    prefs: Signal<GenrePrefs>,
    /// 明るさ (供給設定を送るときに一緒に送る)
    mood: Signal<Option<i8>>,
    send: Send,
    file: Option<Rc<std::path::PathBuf>>,
    /// 保存の失敗を出す下端の赤い行 ([`Sigs::note`])
    note: Signal<Option<String>>,
    /// 保存の失敗を一度出した
    warned: Rc<Cell<bool>>,
    /// ジャンルのダイアログを開いている
    open: Signal<bool>,
}

impl GenreSel {
    /// 選択を変える (エンジンへ送り、前回の選択として書く)
    fn set(&self, on: GenreToggles) {
        (self.send)(Command::SetSupply(supply_options(
            &on,
            self.mood.get_untracked(),
        )));
        self.prefs.update(|p| p.last = genre_prefs::ids(&on));
        self.on.set(on);
        self.save();
    }

    /// ファイルに書く。書けなければ保存せずに続け、エラーは最初の 1 回だけ出す
    fn save(&self) {
        let Some(f) = &self.file else { return };
        if let Err(e) = self.prefs.with_untracked(|p| genre_prefs::write(f, p))
            && !self.warned.replace(true)
        {
            eprintln!("ジャンルの選択を保存できません: {e}");
            self.note.set(Some(format!(
                "ジャンルの選択を保存できません (保存せずに続けます): {e}"
            )));
        }
    }

    /// 1 つのジャンルのトグル (登録簿の `i` 番目)
    fn toggle(&self, i: usize, label: &'static str) -> Div {
        let (g, on) = (self.clone(), self.on);
        small_toggle(
            Binding::new(
                move || on.with(|v| v[i]),
                move |x| {
                    let mut v = on.get_untracked();
                    v[i] = x;
                    g.set(v);
                },
            ),
            label,
        )
    }

    /// 系統の見出し: 押すと、全部 ON でなければ全部 ON に、全部 ON なら全部 OFF に。
    /// 全部 ON は押された見た目、一部 / 全部 OFF は数 (例 `ハウス系 2/4`) で分かる
    fn group_head(&self, label: &'static str, idx: Rc<Vec<usize>>) -> Div {
        let (g, on) = (self.clone(), self.on);
        let (i1, i2) = (idx.clone(), idx.clone());
        small_toggle(
            Binding::new(
                move || on.with(|v| i1.iter().all(|&i| v[i])),
                move |x| {
                    let mut v = on.get_untracked();
                    for &i in i2.iter() {
                        v[i] = x;
                    }
                    g.set(v);
                },
            ),
            move || {
                let n = on.with(|v| idx.iter().filter(|&&i| v[i]).count());
                format!("{label} {n}/{}", idx.len())
            },
        )
        .w(GROUP_W)
        .flex_none()
    }
}

/// 小さめのトグル (高さ 23 px。行の高さは GENRE_LINE_H)
fn small_toggle(b: Binding<bool>, label: impl IntoTextSource) -> Div {
    toggle_button(b, label).px(7.0).py(2.0).text_size(12.0)
}

/// 設定のカードのジャンルの行に出すまとめ (一致するプリセットの名前、ON の数と表示名)
fn genre_summary(on: &[bool], prefs: &GenrePrefs) -> String {
    let n = on.iter().filter(|x| **x).count();
    let body = if n == 0 || n == on.len() {
        format!("全ジャンル ({})", on.len())
    } else {
        let names: Vec<&str> = crate::compose::genres()
            .iter()
            .zip(on)
            .filter(|(_, on)| **on)
            .map(|(d, _)| d.label)
            .collect();
        format!("{n}/{}: {}", on.len(), names.join(", "))
    };
    match prefs.matching(on) {
        Some(p) => format!("[{p}] {body}"),
        None => body,
    }
}

/// 設定のカードのジャンルの行: 「選ぶ…」でダイアログを開く。右にいまの選択のまとめ (1 行。はみ出しは切る)
fn genre_row(g: &GenreSel) -> View {
    let (on, prefs, open) = (g.on, g.prefs, g.open);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(6.0)
        .child(
            icon_button(icons::TUNE, "ジャンル…")
                .px(7.0)
                .py(2.0)
                .text_size(12.0)
                .flex_none()
                .on_click(move |_| open.set(true)),
        )
        .child(muted(move || prefs.with(|p| on.with(|o| genre_summary(o, p)))).flex_1())
        .into_view()
}

/// ジャンルを選ぶダイアログ。系統ごとに 1 行 (左に見出し、右にその系統のトグル)、下にプリセット。
/// 窓に入らなければ中をスクロールする
fn genre_dialog(g: GenreSel) -> Show {
    let open = g.open;
    styled_dialog(
        move || open.get(),
        move || open.set(false),
        move || genre_dialog_body(&g, open),
        DialogParts::new().surface(|s, _| s.w(pct(100.0)).max_w(DIALOG_MAX_W).overflow_y_scroll()),
    )
}

fn genre_dialog_body(g: &GenreSel, open: Signal<bool>) -> Div {
    let all = crate::compose::genres();
    let groups: Vec<View> = crate::compose::genres_by_group()
        .into_iter()
        .map(|(grp, defs)| {
            let idx: Vec<usize> = defs
                .iter()
                .filter_map(|d| all.iter().position(|x| x.id == d.id))
                .collect();
            let toggles: Vec<View> = defs
                .iter()
                .zip(&idx)
                .map(|(d, &i)| g.toggle(i, d.label).into_view())
                .collect();
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(6.0)
                .child(g.group_head(grp.label(), Rc::new(idx)))
                .child(
                    div()
                        .flex_1()
                        .min_w(0.0)
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(6.0)
                        .children(toggles),
                )
                .into_view()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .gap(6.0)
        .p(16.0)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(6.0)
                .child(
                    line("ジャンルを選ぶ", 14.0)
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex_1(),
                )
                .child(button("閉じる").flex_none().on_click(move |_| open.set(false))),
        )
        .children(groups)
        .child(divider())
        .child(preset_rows(g))
        .child(note(format!(
            "全部 OFF は全ジャンル扱い。選択とプリセットは保存先の {} に書く (名前の変更はファイルを手で編集)",
            genre_prefs::FILE
        )))
}

/// プリセット: 名前を入れて「保存」(同じ名前は上書き)、「削除」。下に並ぶプリセットを押すと適用し、名前の欄に入れる。
/// いまの選択と同じ中身のプリセットは押された見た目になる
fn preset_rows(g: &GenreSel) -> Div {
    let (on, prefs) = (g.on, g.prefs);
    let name = signal(String::new());
    let msg = signal(String::new());
    let (g1, g2, g3) = (g.clone(), g.clone(), g.clone());
    let presets = memo(move || prefs.with(|p| p.presets.clone()));
    div()
        .flex()
        .flex_col()
        .gap(6.0)
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(6.0)
                .child(line("プリセット", 12.0).w(GROUP_W).flex_none())
                .child(text_field(name).w(180.0).text_size(12.0).py(2.0))
                .child(
                    button("保存")
                        .px(7.0)
                        .py(2.0)
                        .text_size(12.0)
                        .on_click(move |_| {
                            let n = name.get_untracked();
                            let r = prefs.update(|p| p.save_preset(&n, &on.get_untracked()));
                            match r {
                                Ok(()) => {
                                    g1.save();
                                    msg.set(format!("「{}」に保存しました", n.trim()));
                                }
                                Err(e) => msg.set(e),
                            }
                        }),
                )
                .child(
                    button("削除")
                        .px(7.0)
                        .py(2.0)
                        .text_size(12.0)
                        .on_click(move |_| {
                            let n = name.get_untracked();
                            if prefs.update(|p| p.delete_preset(&n)) {
                                g2.save();
                                msg.set(format!("「{}」を削除しました", n.trim()));
                            } else {
                                msg.set("その名前のプリセットはありません".into());
                            }
                        }),
                )
                .child(muted(move || msg.get()).flex_1()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(6.0)
                .child(dyn_view(move || {
                    let list = presets.get();
                    if list.is_empty() {
                        return muted("(プリセットはまだありません)").into_view();
                    }
                    let chips: Vec<View> = list
                        .into_iter()
                        .map(|p| {
                            let g = g3.clone();
                            let (ids, label) = (p.genres.clone(), p.name.clone());
                            let mine = genre_prefs::toggles(&p.genres).0;
                            small_toggle(
                                Binding::new(
                                    move || on.with(|o| genre_prefs::same(o, &mine)),
                                    move |_| {
                                        let (v, unknown) = genre_prefs::toggles(&ids);
                                        g.set(v);
                                        name.set(p.name.clone());
                                        msg.set(if unknown.is_empty() {
                                            String::new()
                                        } else {
                                            format!(
                                                "知らないジャンルを飛ばしました: {}",
                                                unknown.join(", ")
                                            )
                                        });
                                    },
                                ),
                                label,
                            )
                            .into_view()
                        })
                        .collect();
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(6.0)
                        .children(chips)
                        .into_view()
                })),
        )
}

/// 明るさの設定 (おまかせ + 5 段階)。スライダーで段階 (-2〜+2) を選び、横の「おまかせ」で切り替える。
/// おまかせの間はスライダーを薄くし、動かすとおまかせが外れる。
/// 次に作曲する曲から効く (再生中の曲と、作曲済み・レンダリング中の次の曲は変わらない)
fn mood_row(s: Sigs, send: &Send, genres: Signal<GenreToggles>, mood: Signal<Option<i8>>) -> View {
    // おまかせの間もスライダーの位置は残す (最後に選んだ段階。初めは中間)
    let step = signal(mood.get_untracked().unwrap_or(0));
    let set = {
        let send = send.clone();
        move |m: Option<i8>| {
            mood.set(m);
            send(Command::SetSupply(supply_options(&genres.get(), m)));
        }
    };
    let set2 = set.clone();
    let level = stepped_slider(
        Binding::new(
            move || step.get() as f32,
            move |v: f32| {
                let v = v.round() as i8;
                step.set(v);
                set(Some(v));
            },
        ),
        -2.0,
        2.0,
        1.0,
    )
    .flex_1()
    .min_w(0.0)
    .dyn_style(move |st| st.opacity(if mood.get().is_none() { 0.4 } else { 1.0 }));
    let auto = checkbox(
        Binding::new(
            move || mood.get().is_none(),
            move |on| set2(if on { None } else { Some(step.get_untracked()) }),
        ),
        "おまかせ",
    )
    .flex_none()
    .text_size(12.0);
    div()
        .flex()
        .flex_col()
        .gap(4.0)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(6.0)
                .child(line("明るさ", 12.0).flex_none())
                .child(help(
                    "次に作曲する曲の明るさ (長調・短調への寄せ方)\n・-2: とても暗い\n・+2: とても明るい\n・おまかせ: 曲ごとに選ぶ\n作曲済み・レンダリング中の次の曲には効かない",
                    false,
                ))
                .child(level)
                .child(
                    line(
                        move || mood.get().map_or("おまかせ".into(), |m| if m == 0 { "0".into() } else { format!("{m:+}") }),
                        12.0,
                    )
                    .w(48.0)
                    .flex_none(),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(auto)
                .child(muted(move || {
            // 次の曲の譜面がある (レンダリング中なら曲名が入る。未定・停止中は無い)
            let next = s.next.title.with(|t| t != "(未定)" && t != "-");
            if next {
                "次の次の曲から反映"
            } else {
                "次の曲から反映"
            }
        })))
        .into_view()
}

/// 楽曲の設定: ジャンル (「選ぶ…」でダイアログ) と明るさ
fn genre_card(s: Sigs, send: &Send, g: &GenreSel) -> Div {
    section_help(
        "楽曲の設定",
        "これから作曲する曲のジャンルと明るさ\n・ジャンルを全部 OFF にすると全ジャンル\n・選択は保存して、次の起動でも使う",
    )
        .child(genre_row(g))
        .child(mood_row(s, send, g.on, g.mood))
}

/// システムの設定 (出力先・表示タイミング) の状態。中身は「設定…」のダイアログ ([`settings_dialog`]) に出し、
/// 閉じても選択を保つように signal はここで持つ
#[derive(Clone, Copy)]
struct SysSettings {
    devices: fn() -> Result<Vec<String>, String>,
    /// 選んだ出力 (None = OS の既定)
    device: Signal<Option<String>>,
    /// 表示の遅れの微調整 (ms)
    offset_ms: Signal<f32>,
    /// ダイアログを開いている
    open: Signal<bool>,
    /// テーマの選び方と、その保存先 (None なら保存しない)
    theme: Signal<ThemeMode>,
    settings_file: Signal<Option<std::path::PathBuf>>,
}

/// 「システムに従う」のとき、OS の設定が変わったら数秒で追従する。OS に聞くのは外のコマンド (数 ms) なので
/// 別のスレッドで聞き、答えは次の回に使う (UI のスレッドを待たせない)
fn follow_system_theme(mode: Signal<ThemeMode>, seen: Arc<std::sync::atomic::AtomicU8>) {
    use std::sync::atomic::Ordering::Relaxed;
    if mode.get_untracked() == ThemeMode::System {
        // 0 = まだ分からない、1 = ダーク、2 = ライト
        match seen.load(Relaxed) {
            1 => theme::apply(true),
            2 => theme::apply(false),
            _ => {}
        }
        let s = seen.clone();
        std::thread::spawn(move || {
            if let Some(d) = theme::system_dark() {
                s.store(if d { 1 } else { 2 }, Relaxed);
            }
        });
    }
    set_timeout(Duration::from_secs(3), move || {
        follow_system_theme(mode, seen)
    });
}

/// システムの設定のカード: いまの出力と表示タイミングのまとめ、「設定…」
fn system_card(s: Sigs, sys: SysSettings) -> Div {
    let open = sys.open;
    section_help(
        "システムの設定",
        "出力デバイス・表示タイミング・テーマ・波形の更新は「設定…」で変える",
    )
    .child(muted(move || format!("出力: {}", s.output.get())))
    .child(muted(move || {
        format!("表示タイミング: {:+.0} ms", sys.offset_ms.get())
    }))
    .child(
        div().flex().flex_row().child(
            icon_button(icons::SETTINGS, "設定…")
                .flex_none()
                .on_click(move |_| open.set(true)),
        ),
    )
}

/// システムの設定のダイアログ (出力先・表示タイミング・音切れの回数)。作り方はジャンルのダイアログと同じ
fn settings_dialog(s: Sigs, send: &Send, sys: SysSettings) -> Show {
    let (open, send) = (sys.open, send.clone());
    styled_dialog(
        move || open.get(),
        move || open.set(false),
        move || {
            div()
                .flex()
                .flex_col()
                .gap(8.0)
                .p(16.0)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(6.0)
                        .child(
                            line("システムの設定", 14.0)
                                .font_weight(FontWeight::SEMIBOLD)
                                .flex_1(),
                        )
                        .child(
                            button("閉じる")
                                .flex_none()
                                .on_click(move |_| open.set(false)),
                        ),
                )
                .child(device_row(s, &send, sys))
                .child(offset_row(s, &send, sys.offset_ms))
                .child(theme_row(s, sys))
                .child(viz_rate_row(s, sys))
                .child(muted(move || {
                    format!("出力 {} · {}", s.output.get(), s.load.get())
                }))
        },
        DialogParts::new().surface(|s, _| s.w(pct(100.0)).max_w(560.0).overflow_y_scroll()),
    )
}

/// システムの設定の行の見出し。幅は「表示タイミング」が入る分
fn system_label(t: &'static str) -> Div {
    line(t, 12.0).w(88.0).flex_none()
}

/// 出力先の選択。ダイアログを開くたびに列挙し直す (「再列挙」でも)
fn device_row(s: Sigs, send: &Send, sys: SysSettings) -> View {
    let send = send.clone();
    let device = sys.device;
    let list = signal(Vec::<String>::new());
    let enumerate = move || match (sys.devices)() {
        Ok(l) => list.set(l),
        Err(e) => s.error.set(Some(format!("デバイスの列挙: {e}"))),
    };
    enumerate();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(6.0)
        .child(system_label("出力"))
        // 選択肢は再列挙のたびに作り直す。狭い窓では縮む
        .child(
            div()
                .flex_1()
                .min_w(0.0)
                .max_w(300.0)
                .child(dyn_view(move || {
                    let send = send.clone();
                    select(
                        Binding::new(
                            move || device.get(),
                            move |d| {
                                device.set(d.clone());
                                send(Command::SetDevice(d));
                            },
                        ),
                        list.with(|l| device_options(l)),
                    )
                    .w_full()
                    .into_view()
                })),
        )
        .child(
            icon_button(icons::REFRESH, "再列挙")
                .flex_none()
                .on_click(move |_| enumerate()),
        )
        .into_view()
}

/// 画面の設定 (テーマと波形の更新) を保存する。片方を変えてももう片方が残るように全部書く
fn save_settings(s: Sigs, theme: Signal<ThemeMode>, file: Signal<Option<std::path::PathBuf>>) {
    let settings = theme::Settings {
        theme: theme.get_untracked(),
        viz_rate: s.viz_rate.get_untracked(),
    };
    let r = file.with_untracked(|f| f.as_ref().map_or(Ok(()), |f| theme::write(f, &settings)));
    if let Err(e) = r {
        s.note.set(Some(format!(
            "画面の設定を保存できません (保存せずに続けます): {e}"
        )));
    }
}

/// 波形の更新の頻度。選ぶとすぐ効き、保存する (次の起動でも使う)
fn viz_rate_row(s: Sigs, sys: SysSettings) -> View {
    let (theme, file) = (sys.theme, sys.settings_file);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(6.0)
        .child(system_label("波形の更新"))
        .child(
            select(
                Binding::new(
                    move || s.viz_rate.get(),
                    move |r: VizRate| {
                        s.viz_rate.set(r);
                        save_settings(s, theme, file);
                    },
                ),
                VizRate::ALL.map(|(r, l)| (r, l.to_string())).to_vec(),
            )
            .flex_1()
            .min_w(0.0)
            .max_w(300.0),
        )
        .into_view()
}

/// テーマ (システムに従う / ライト / ダーク)。選ぶとすぐ切り替えて保存する (次の起動でも使う)
fn theme_row(s: Sigs, sys: SysSettings) -> View {
    let (mode, file) = (sys.theme, sys.settings_file);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(6.0)
        .child(system_label("テーマ"))
        .child(
            select(
                Binding::new(
                    move || mode.get(),
                    move |m: ThemeMode| {
                        mode.set(m);
                        theme::apply(m.dark());
                        save_settings(s, mode, file);
                    },
                ),
                ThemeMode::ALL.map(|(m, l)| (m, l.to_string())).to_vec(),
            )
            .flex_1()
            .min_w(0.0)
            .max_w(300.0),
        )
        .into_view()
}

/// 表示の遅れの微調整 (ms)。波形・再生位置の表示を、出力の遅延の見積もり (右に表示) よりさらに遅らせる量。
/// 音より表示が早ければ + へ、遅ければ − へ動かす
fn offset_row(s: Sigs, send: &Send, ms: Signal<f32>) -> View {
    let send = send.clone();
    let max = (engine::MAX_DISPLAY_OFFSET * 1000.0) as f32;
    let pick = slider(
        Binding::new(
            move || ms.get(),
            move |v: f32| {
                let v = (v / 5.0).round() * 5.0;
                ms.set(v);
                send(Command::SetDisplayOffset(v as f64 / 1000.0));
            },
        ),
        -max / 2.0,
        max,
    )
    .flex_1()
    .max_w(300.0);
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(6.0)
        .child(system_label("表示タイミング"))
        .child(help(
            "波形と再生位置の表示を音に合わせる\n・表示が音より早い: + へ\n・表示が音より遅い: − へ",
            false,
        ))
        .child(pick)
        .child(muted(move || {
            let (ring, dev) = s.latency.get();
            format!("{:+.0} ms (自動 {:.0} ms)", ms.get(), (ring + dev) * 1000.0)
        }))
        .into_view()
}

/// 下端の情報バー: エラーがあるときだけ赤い行で出す (ふだんは隠す)
fn footer(s: Sigs) -> View {
    line(
        move || {
            s.error
                .get()
                .map_or(String::new(), |e| format!("エラー: {e}"))
        },
        12.0,
    )
    .flex_none()
    .px(4.0)
    .dyn_style(move |st| {
        let st = st.text_color(theme().danger_text);
        if s.error.with(Option::is_none) || layout().strip {
            st.hidden()
        } else {
            st
        }
    })
    .into_view()
}

// ---------------------------------------------------------------------------
// 起動
// ---------------------------------------------------------------------------

/// `幅x高さ` (論理 px)。[`MIN_WINDOW`] より小さい値はそこまで広げる
fn parse_size(v: &str) -> Result<(i32, i32), String> {
    let bad = || format!("--size: '{v}' (例: 960x560)");
    let (w, h) = v.split_once(['x', 'X', '×']).ok_or_else(bad)?;
    let (w, h): (i32, i32) = (
        w.trim().parse().map_err(|_| bad())?,
        h.trim().parse().map_err(|_| bad())?,
    );
    Ok((w.max(MIN_WINDOW.0 as i32), h.max(MIN_WINDOW.1 as i32)))
}

/// 窓の最小サイズ。AntiWebUI に API が無いので macOS は AppKit を直接呼ぶ。
/// それ以外の OS では何もしない (ページの min_w / min_h で、それより小さい窓では右下が切れる)
#[cfg(target_os = "macos")]
fn set_min_window_size(w: f64, h: f64) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSSize;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    for win in NSApplication::sharedApplication(mtm).windows().iter() {
        win.setContentMinSize(NSSize::new(w, h));
    }
}

#[cfg(not(target_os = "macos"))]
fn set_min_window_size(_w: f64, _h: f64) {}

/// `infinity-bgm [gui] [譜面.yaml ...] [--device 名|null] [--volume 0〜1] [--mute] [--resume] [--genre a,b,...] [--transition 種類] [--priority low|normal] [--render-threads N] [--save-dir DIR] [--no-viz] [--quit-after 秒] [--size 幅x高さ] [--display-offset ms]`。
/// 譜面を指定すると、最初にそれらを順に再生してから作曲に移る
/// 読めなかったプラグインのファイル (下端の赤い行に最初の 1 件と件数。全部は標準エラーに出ている)
fn plugin_error() -> Option<String> {
    let e: Vec<&String> = crate::plugins::errors()
        .iter()
        .chain(crate::compose::genre_errors())
        .collect();
    let first = e.first()?;
    Some(match e.len() {
        1 => format!("プラグイン: {first}"),
        n => format!("プラグイン: {first} (ほか {} 件。標準エラーを参照)", n - 1),
    })
}

pub fn run(args: &[String]) -> Result<(), String> {
    let mut cfg = Config {
        seed: engine::time_seed(), // 起動のたびに違う曲順
        ..Config::default()
    };
    let (mut viz, mut quit_after, mut files) = (true, None, vec![]);
    let mut size = (DEFAULT_WINDOW.0 as i32, DEFAULT_WINDOW.1 as i32);
    let mut mood = None;
    let mut mute = false;
    let mut resume = false;
    let mut skip_after = None;
    let mut pause_after = None;
    let mut stop_after = None;
    let mut scrub_after = None;
    let mut genre_arg = vec![];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} の値がありません"));
        match a.as_str() {
            "--device" => cfg.device = Some(val()?),
            "--volume" => cfg.volume = val()?.parse().map_err(|e| format!("--volume: {e}"))?,
            "--priority" => {
                let v = val()?;
                cfg.priority = crate::engine::Priority::parse(&v)
                    .ok_or(format!("--priority は low か normal ('{v}')"))?
            }
            "--render-threads" => {
                cfg.render_threads = crate::engine::parse_render_threads(&val()?)?
            }
            "--save-dir" => cfg.save_dir = Some(val()?.into()),
            "--no-viz" => viz = false,
            "--mute" => mute = true,
            "--resume" => resume = true,
            "--mood" => mood = crate::compose::parse_mood(&val()?)?,
            "--genre" => {
                for g in val()?.split(',') {
                    genre_arg.push(crate::compose::parse_genre(g)?.id);
                }
            }
            "--size" => size = parse_size(&val()?)?,
            "--display-offset" => {
                let ms: f64 = val()?
                    .parse()
                    .map_err(|e| format!("--display-offset: {e}"))?;
                cfg.display_offset = ms / 1000.0;
            }
            "--transition" => {
                let v = val()?;
                cfg.transition = match v.as_str() {
                    "auto" => None,
                    _ => Some(TransitionKind::parse(&v).ok_or(format!("不明な種類 '{v}'"))?),
                }
            }
            "--quit-after" => {
                quit_after = Some(
                    val()?
                        .parse::<f64>()
                        .map_err(|e| format!("--quit-after: {e}"))?,
                )
            }
            // 試験用: 指定秒後にスキップボタンと同じコマンドを送る
            "--skip-after" => {
                skip_after = Some(
                    val()?
                        .parse::<f64>()
                        .map_err(|e| format!("--skip-after: {e}"))?,
                )
            }
            // 試験用: 指定秒後に一時停止ボタンと同じコマンドを送る
            "--pause-after" => {
                pause_after = Some(
                    val()?
                        .parse::<f64>()
                        .map_err(|e| format!("--pause-after: {e}"))?,
                )
            }
            // 試験用: 指定秒後に停止ボタンと同じコマンドを送る
            "--stop-after" => {
                stop_after = Some(
                    val()?
                        .parse::<f64>()
                        .map_err(|e| format!("--stop-after: {e}"))?,
                )
            }
            // 試験用: 指定秒後に波形をつかみ、2 秒戻して 3 秒進め、0.5 秒止めて離す (エンジンへのコマンドだけ。
            // 画面のドラッグと同じく 30 Hz で送る)
            "--scrub-after" => {
                scrub_after = Some(
                    val()?
                        .parse::<f64>()
                        .map_err(|e| format!("--scrub-after: {e}"))?,
                )
            }
            _ if !a.starts_with("--") => files.push(a.clone()),
            _ => return Err(format!("不明な引数 '{a}'")),
        }
    }
    let save_dir = cfg
        .save_dir
        .get_or_insert_with(engine::default_save_dir)
        .clone();
    let state_file = crate::resume::path(&save_dir);
    // 画面の設定 (テーマ)。無い・壊れているときは既定値
    let settings_file = theme::path(&save_dir);
    let settings = theme::read(&settings_file);
    // ジャンルの選び方 (前回の選択とプリセット)。読めなければ警告して空から (壊れたファイルは .broken に写してある)
    let genre_file = genre_prefs::path(&save_dir);
    let prefs = genre_prefs::read(&genre_file).unwrap_or_else(|e| {
        eprintln!("ジャンルの選び方を読めないので空から始めます: {e}");
        None
    });
    // --resume で読めた前回の状態のジャンル
    let mut resumed_genres = None;
    // 前回までに鳴った曲 (再開した曲の前。次の曲が直近の曲と似ないように覚えておく)
    let mut history = vec![];
    // 手で起動したときは止まった状態で待つ (再生ボタンで鳴る)。--resume は前回の状態に従う
    // (状態を読めないときは配信の自動更新で音を止めないよう再生する)
    let mut start_paused = !resume;
    if resume {
        // 前回の続き: 音量・ミュート・つなぎ・ジャンル・明るさは状態ファイルの値 (引数より優先)。
        // 曲は保存した譜面から描画し直し、その位置を含む小節の頭から始める
        match crate::resume::read(&state_file) {
            Ok(rs) => {
                (cfg.volume, mute, mood) = (rs.volume, rs.mute, rs.mood);
                cfg.transition = rs.transition.as_deref().and_then(TransitionKind::parse);
                resumed_genres = Some(rs.genres.clone());
                start_paused = !rs.playing;
                match rs.score.as_ref().map(|p| (p, engine::load_score(p))) {
                    Some((p, Ok(_))) => {
                        eprintln!("前回の続きから: {} の {:.0} 秒付近", rs.title, rs.position);
                        files.insert(0, p.display().to_string());
                        cfg.resume_at = Some(rs.position);
                        history = crate::resume::before(p, crate::compose::REROLL_RECENT - 1);
                    }
                    Some((_, Err(e))) => {
                        eprintln!("前回の曲を読めないので新しい曲から始めます: {e}")
                    }
                    None => eprintln!("前回の曲が分からないので新しい曲から始めます"),
                }
            }
            Err(e) => eprintln!("前回の状態を読めないので普通に起動します: {e}"),
        }
    }
    // 優先順位: --resume の前回の状態 > --genre > genres.state の前回の選択 > 全部
    let genres = genre_prefs::startup(resumed_genres.as_deref(), &genre_arg, prefs.as_ref());
    cfg.supply.mood = mood;
    cfg.supply.genres = supply_options(&genres, mood).genres;
    // 指定の譜面を先に使い、尽きたら作曲する
    let sup = |seed| supplier(seed, files.clone(), history.clone());
    // 出力デバイスを開けなくても GUI は開く (音を出さずに動かし、画面でデバイスを選び直せる)
    let (engine, startup_error) = match Engine::start(cfg.clone(), sup(cfg.seed)) {
        Ok(e) => (e, None),
        Err(e) => {
            let null = Config {
                device: Some(NULL_DEVICE.into()),
                ..cfg.clone()
            };
            let msg = format!("{e}。音を出さずに動かしています (出力を選び直してください)");
            (Engine::start(null, sup(cfg.seed))?, Some(msg))
        }
    };
    if start_paused {
        engine.send(Command::SetPaused(true));
    }
    let tx = engine.sender();
    let engine = Rc::new(engine);
    let e = engine.clone();
    let opts = ViewOptions {
        viz,
        volume: cfg.volume,
        mute,
        device: cfg.device.clone(),
        transition: cfg.transition,
        // デバッグビルドの警告は他のエラーが無いときの下端の赤い行に出し続ける (窓のタイトルにも出す)
        startup_error: startup_error
            .or(crate::DEBUG_BUILD_WARNING.map(String::from))
            .or(plugin_error()),
        mood,
        display_offset: cfg.display_offset,
        genres,
        genre_prefs: prefs.unwrap_or_default(),
        genre_file: Some(genre_file),
        state_file: Some(state_file),
        theme: settings.theme,
        viz_rate: settings.viz_rate,
        settings_file: Some(settings_file),
    };
    let result = App::new()
        .title(if crate::DEBUG_BUILD_WARNING.is_some() {
            "infinity-bgm [デバッグビルド: 遅い。--release で実行してください]"
        } else {
            "infinity-bgm"
        })
        .size(size.0, size.1)
        .run(move || {
            theme::apply(settings.theme.dark());
            // 窓が開いてから (root を作った後) 最小サイズを付ける
            set_timeout(Duration::ZERO, || {
                set_min_window_size(MIN_WINDOW.0 as f64, MIN_WINDOW.1 as f64)
            });
            if let Some(secs) = quit_after {
                set_timeout(Duration::from_secs_f64(secs), close_window);
            }
            if let Some(secs) = skip_after {
                let tx = tx.clone();
                set_timeout(Duration::from_secs_f64(secs), move || {
                    let _ = tx.send(Command::Skip);
                });
            }
            if let Some(secs) = pause_after {
                let tx = tx.clone();
                set_timeout(Duration::from_secs_f64(secs), move || {
                    let _ = tx.send(Command::SetPaused(true));
                });
            }
            if let Some(secs) = stop_after {
                let tx = tx.clone();
                set_timeout(Duration::from_secs_f64(secs), move || {
                    let _ = tx.send(Command::Stop);
                });
            }
            if let Some(secs) = scrub_after {
                let tx = tx.clone();
                set_timeout(Duration::from_secs_f64(secs), move || {
                    let _ = tx.send(Command::Grab);
                    // 1 秒で 2 秒戻す、1 秒で 3 秒進める、0.5 秒止める、離す
                    let steps = (0..30).map(|_| -2.0 / 30.0).chain((0..30).map(|_| 0.1));
                    for (k, d) in steps.chain((0..15).map(|_| 0.0)).enumerate() {
                        let tx = tx.clone();
                        set_timeout(VIZ_PERIOD * (k as u32 + 1), move || {
                            let _ = tx.send(Command::ScrubBy(d * SR));
                        });
                    }
                    let tx = tx.clone();
                    set_timeout(VIZ_PERIOD * 76, move || {
                        let _ = tx.send(Command::Release);
                    });
                });
            }
            view(tx, move || e.status(), engine::list_devices, opts)
        })
        .map_err(|e| e.to_string());
    let st = engine.status();
    eprintln!(
        "終了: トランジション {} 回, アンダーラン {}, xrun {}",
        st.transitions, st.underruns, st.xruns
    );
    // 窓のクロージャが Engine を持ったままのことがあるので、明示的に止める
    engine.send(Command::Quit);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::{GENRES, Genre};
    use crate::engine::SupplyOptions;
    use anti_webui::core::Ui;
    use anti_webui::core::event::{Modifiers, PointerButton, WindowEvent};
    use anti_webui::core::geometry::{PointF, Scale, SizeI};
    use anti_webui::core::tree::{NodeKind, with_doc};
    use std::sync::mpsc;
    use std::time::Instant;

    fn fake_status() -> Status {
        Status {
            current: Some(TrackStatus {
                title: "Neon Highway".into(),
                genre: Genre::Uplifting.id(),
                bpm: 138.0,
                speed: 1.0,
                key: "A minor".into(),
                length: 60.0,
                position: 83.0 / 2.0,
                section: Some("drop A".into()),
                bar: 13,
                mood: None,
            }),
            // 次の曲は譜面ができてレンダリング中
            rendering: Some(("Sunset Drive".into(), Genre::PeakTime.id(), 0.4)),
            device: "テスト出力".into(),
            sample_rate: 48_000,
            ..Status::default()
        }
    }

    /// ダイアログの、系統の行を除いた高さ (題・区切り・プリセットの 2 行・注記・余白。窓の外の余白 48 も含む)
    const DIALOG_FIXED_H: f32 = 196.0;
    /// ジャンルのトグルの 1 行の高さ (トグル 23 px + 行の間 6 px)
    const GENRE_LINE_H: f32 = 29.0;

    /// 幅 `w` の窓で、ダイアログの系統の行 (`groups` は系統ごとの表示名) が折り返して合わせて何行になるかの見積もり。
    /// 文字幅は 12 px の欧文の平均 6.8 px、トグルの左右の余白と枠 16 px、間 6 px
    fn dialog_lines(w: f32, groups: &[Vec<&str>]) -> usize {
        let inner = (w - 48.0).min(DIALOG_MAX_W) - 32.0 - GROUP_W - 6.0;
        groups
            .iter()
            .map(|labels| {
                let (mut lines, mut x) = (1, 0.0);
                for l in labels {
                    let tw = 6.8 * l.chars().count() as f32 + 16.0;
                    if x > 0.0 && x + 6.0 + tw > inner {
                        (lines, x) = (lines + 1, tw);
                    } else {
                        x += if x > 0.0 { 6.0 } else { 0.0 } + tw;
                    }
                }
                lines
            })
            .sum()
    }

    /// ダイアログ全体が入る窓の高さ (これより低い窓ではダイアログの中をスクロールする)
    fn dialog_h(w: f32, groups: &[Vec<&str>]) -> f32 {
        // プリセットの行 (見出し・名前の欄 180・保存・削除) は狭いと折り返す
        let preset_wraps = (w - 48.0).min(DIALOG_MAX_W) - 32.0 < GROUP_W + 180.0 + 110.0;
        DIALOG_FIXED_H + GENRE_LINE_H * (dialog_lines(w, groups) + preset_wraps as usize) as f32
    }

    fn fake_devices() -> Result<Vec<String>, String> {
        Ok(vec!["* 内蔵スピーカー".into(), "  USB DAC".into()])
    }

    fn opts(viz: bool) -> ViewOptions {
        ViewOptions {
            viz,
            volume: 0.5,
            mute: false,
            device: None,
            transition: None,
            startup_error: None,
            mood: None,
            display_offset: 0.0,
            genres: vec![true; GENRES.len()],
            genre_prefs: GenrePrefs::default(),
            genre_file: None,
            state_file: None,
            theme: ThemeMode::Dark,
            viz_rate: VizRate::Hz30,
            settings_file: None,
        }
    }

    fn start(viz: bool) -> (Ui, mpsc::Receiver<Command>) {
        start_with(opts(viz))
    }

    fn start_with(o: ViewOptions) -> (Ui, mpsc::Receiver<Command>) {
        let (tx, rx) = mpsc::channel();
        let mut ui = Ui::new(move || {
            set_theme(Theme::dark());
            view(tx, fake_status, fake_devices, o)
        });
        ui.handle_event(WindowEvent::Resized {
            size: SizeI::new(DEFAULT_WINDOW.0 as i32, DEFAULT_WINDOW.1 as i32),
            scale: Scale::ONE,
        });
        ui.handle_event(WindowEvent::Focused(true));
        ui.update();
        let _ = ui.paint(Instant::now());
        (ui, rx)
    }

    fn text_rect_middle(s: &str) -> (f32, f32) {
        with_doc(|d| {
            let id = d
                .nodes
                .iter()
                .find_map(|(id, n)| match &n.kind {
                    NodeKind::Text(t) if t.text == s => Some(id),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("テキスト {s} がありません"));
            let r = d.window_rect(id).expect("配置");
            (
                r.x as f32 + r.width as f32 / 2.0,
                r.y as f32 + r.height as f32 / 2.0,
            )
        })
    }

    fn has_text(s: &str) -> bool {
        with_doc(|d| {
            d.nodes
                .iter()
                .any(|(_, n)| matches!(&n.kind, NodeKind::Text(t) if t.text == s))
        })
    }

    fn click(ui: &mut Ui, s: &str) {
        let (x, y) = text_rect_middle(s);
        ui.handle_event(WindowEvent::PointerMoved {
            position: PointF::new(x, y),
            modifiers: Modifiers::default(),
        });
        for pressed in [true, false] {
            ui.handle_event(WindowEvent::PointerButton {
                position: PointF::new(x, y),
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
                time: 0,
            });
        }
        ui.update();
    }

    fn key_m(ui: &mut Ui, modifiers: Modifiers) {
        use anti_webui::core::event::{Key, KeyEvent};
        for pressed in [true, false] {
            ui.handle_event(WindowEvent::Key(KeyEvent {
                key: Key::Character("m".into()),
                text: Some("m".into()),
                modifiers,
                pressed,
                repeat: false,
            }));
        }
        ui.update();
    }

    // アイコンだけのボタンの文字 (テキストのノードはアイコンの 1 文字)
    fn pause_icon() -> String {
        icon_char(icons::PAUSE)
    }
    fn play_icon() -> String {
        icon_char(icons::PLAY_ARROW)
    }
    fn stop_icon() -> String {
        icon_char(icons::STOP)
    }
    fn skip_icon() -> String {
        icon_char(icons::SKIP_NEXT)
    }
    fn mute_icon() -> String {
        icon_char(icons::VOLUME_UP)
    }
    fn muted_icon() -> String {
        icon_char(icons::VOLUME_OFF)
    }

    /// 見えている「?」のボタンの中心 (上から、左から順)
    fn help_buttons() -> Vec<(f32, f32)> {
        let q = icon_char(icons::QUESTION_MARK);
        with_doc(|d| {
            let mut v: Vec<(f32, f32)> = d
                .nodes
                .iter()
                .filter(|(_, n)| n.visible && matches!(&n.kind, NodeKind::Text(t) if t.text == q))
                .filter_map(|(id, _)| d.visible_window_rect(id))
                .filter(|r| r.width > 0)
                .map(|r| {
                    (
                        r.y as f32 + r.height as f32 / 2.0,
                        r.x as f32 + r.width as f32 / 2.0,
                    )
                })
                .collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v.into_iter().map(|(y, x)| (x, y)).collect()
        })
    }

    /// 「?」: 押すと説明が出る。開いている間の押下は (メニューと同じく) 閉じるだけで、下の部品には届かない。
    /// なので「?」をもう一度押すと閉じ、別の「?」は閉じてからもう一度押すと開く。同時に開くのは 1 つ
    /// 組み込みのジャンルは、どれもタグの説明を持つ (足し忘れの検知)
    #[test]
    fn every_builtin_genre_has_blurb() {
        for g in crate::compose::genres()
            .iter()
            .filter(|g| g.genre.is_some())
        {
            assert!(genre_blurb(g.label).is_some(), "{}", g.label);
        }
    }

    #[test]
    fn help_buttons_open_one_at_a_time() {
        let (mut ui, rx) = start(true);
        let _ = sent(&rx);
        let b = help_buttons();
        // カード 7 枚 (波形とメーター・A・B・再生・次の曲の操作・楽曲・システム) + 明るさ (つなぎ方は次の曲の操作の見出しに)
        assert_eq!(b.len(), 8, "{b:?}");
        let viz = "・上が A (再生中)";
        let a = "A: いま鳴っている曲";
        let press = |ui: &mut Ui, x: f32, y: f32| {
            click_at(ui, x, y, Modifiers::default());
            ui.tick(Instant::now());
            ui.update();
            let _ = ui.paint(Instant::now());
        };
        press(&mut ui, b[0].0, b[0].1);
        assert!(text_starting(viz).is_some());
        press(&mut ui, b[1].0, b[1].1);
        assert!(text_starting(viz).is_none() && text_starting(a).is_none());
        press(&mut ui, b[1].0, b[1].1);
        assert!(text_starting(a).is_some());
        // もう一度押すと閉じる
        press(&mut ui, b[1].0, b[1].1);
        assert!(text_starting(a).is_none());
        // 開いている間に一時停止を押しても、閉じるだけ
        press(&mut ui, b[1].0, b[1].1);
        assert!(text_starting(a).is_some());
        let (x, y) = text_rect_middle(&pause_icon());
        press(&mut ui, x, y);
        let c = sent(&rx);
        assert!(text_starting(a).is_none() && c.is_empty(), "{c:?}");
    }

    fn sent(rx: &mpsc::Receiver<Command>) -> Vec<Command> {
        rx.try_iter().collect()
    }

    #[test]
    fn buttons_send_commands() {
        let (mut ui, rx) = start(true);
        assert_eq!(sent(&rx), vec![Command::SetVisualizer(true)]);
        // 状態が画面に出ている
        assert!(has_text("Neon Highway"));
        assert!(has_text("Uplifting Trance"));
        assert!(has_text("0:41/1:00・13 小節目・138 bpm・A minor"));
        assert!(has_text("drop A"));
        // レンダリング中の次の曲は曲名とジャンルが出る (進捗も)
        assert!(has_text("Sunset Drive") && has_text("Peak Time Techno"));
        assert!(has_text("レンダリング中 40%"));

        click(&mut ui, &pause_icon());
        assert_eq!(sent(&rx), vec![Command::SetPaused(true)]);
        assert!(has_text(&play_icon()) && !has_text(&pause_icon()));
        click(&mut ui, &play_icon());
        assert_eq!(sent(&rx), vec![Command::SetPaused(false)]);

        click(&mut ui, &skip_icon());
        assert_eq!(sent(&rx), vec![Command::Skip]);

        // 次の曲を作り直す
        click(&mut ui, &icon_char(icons::AUTORENEW));
        assert_eq!(sent(&rx), vec![Command::Regenerate]);

        // 停止: 停止を送り、再生のアイコンになる。停止中は停止・スキップを押せない。再生で始め直す
        click(&mut ui, &stop_icon());
        assert_eq!(sent(&rx), vec![Command::Stop]);
        assert!(has_text(&play_icon()));
        click(&mut ui, &stop_icon());
        click(&mut ui, &skip_icon());
        assert!(sent(&rx).is_empty());
        click(&mut ui, &play_icon());
        assert_eq!(sent(&rx), vec![Command::SetPaused(false)]);

        // ミュートは音量 0 を送り、解除でスライダーの音量 (0.5) に戻す。M キーでも切り替わる
        click(&mut ui, &mute_icon());
        assert_eq!(sent(&rx), vec![Command::SetVolume(0.0)]);
        assert!(has_text(&muted_icon()) && has_text("50%"));
        click(&mut ui, &muted_icon());
        assert_eq!(sent(&rx), vec![Command::SetVolume(0.5)]);
        key_m(&mut ui, Modifiers::default());
        assert_eq!(sent(&rx), vec![Command::SetVolume(0.0)]);
        key_m(&mut ui, Modifiers::PRIMARY);
        assert!(sent(&rx).is_empty(), "⌘M / Ctrl+M では切り替えない");
        key_m(&mut ui, Modifiers::default());
        assert_eq!(sent(&rx), vec![Command::SetVolume(0.5)]);

        // ジャンルは「ジャンル…」のダイアログで (既定の 960×560 のまま)
        open_genres(&mut ui);
        click(&mut ui, "Piano House");
        let without_house = SupplyOptions {
            genres: GENRES
                .into_iter()
                .filter(|&g| g != Genre::PianoHouse)
                .map(Genre::id)
                .collect(),
            after: None,
            mood: None,
        };
        assert_eq!(sent(&rx), vec![Command::SetSupply(without_house)]);
        click(&mut ui, "閉じる");
        assert!(!has_text("ジャンルを選ぶ"));

        // 出力・表示タイミングは「設定…」のダイアログで。再列挙はコマンドを送らない。選択肢は列挙結果から
        assert!(!has_text("再列挙"));
        click(&mut ui, "設定…");
        let _ = ui.paint(Instant::now());
        assert!(has_text("表示タイミング"));
        click(&mut ui, "再列挙");
        assert!(sent(&rx).is_empty());
        assert!(has_text("OS の既定 (内蔵スピーカー)"));
        click(&mut ui, "閉じる");
        assert!(!has_text("再列挙"));
    }

    /// 見えている部分の矩形 (隠れていれば幅 0)
    fn shown(s: &str) -> (i32, i32, i32, i32) {
        with_doc(|d| {
            let id = d
                .nodes
                .iter()
                .find_map(|(id, n)| match &n.kind {
                    NodeKind::Text(t) if t.text == s => Some(id),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("テキスト {s} がありません"));
            if !d.nodes[id].visible {
                return (0, 0, 0, 0);
            }
            let r = d.visible_window_rect(id).expect("配置");
            (r.x, r.y, r.width, r.height)
        })
    }

    /// 「波形とメーター」のカードの矩形 (見出しの題 → ボタン → 見出しの行 → カード)
    fn viz_card_rect() -> (i32, i32, i32, i32) {
        with_doc(|d| {
            let id = d
                .nodes
                .iter()
                .find_map(|(id, n)| match &n.kind {
                    NodeKind::Text(t) if t.text == "波形とメーター" => Some(id),
                    _ => None,
                })
                .unwrap();
            let mut id = id;
            for _ in 0..3 {
                id = d.nodes[id].parent.unwrap();
            }
            let r = d.window_rect(id).unwrap();
            (r.x, r.y, r.width, r.height)
        })
    }

    /// 窓の大きさで構成が変わる: どの大きさでも曲名・スキップ・一時停止が窓の中に見え、
    /// 狭い / 低い窓では優先度の低いもの (設定、次の曲のカード) を隠す。拡大波形は幅いっぱいに伸びる。
    /// 設定を出す窓でも拡大波形は 24 px 以上残る (境目の前後の大きさを並べる)
    #[test]
    fn layout_follows_window_size() {
        let (mut ui, _rx) = start(true);
        for (w, h, settings, next) in [
            (960, 560, true, true),
            (880, 720, true, true),
            (1600, 1000, true, true),
            (480, 360, false, false),
            (900, 220, false, false),
            (420, 800, false, true),
            (800, 650, false, true),
            (600, 1080, true, true),
            (400, 240, false, false),
            // 波形とメーターに最小の高さを付ける境目 (A・B を縦に積む狭い窓)
            (420, 810, false, true),
            (420, 809, false, true),
            (600, 690, false, true),
            (600, 689, false, true),
            (880, 560, false, true),
        ]
        .into_iter()
        .chain(
            [
                1200, 960, 940, 939, 880, 800, 720, 719, 600, 500, 476, 475, 420, 400,
            ]
            .into_iter()
            .flat_map(|w| {
                // 設定を出す境目の前後
                let h = settings_h(w as f32).ceil() as i32;
                let next = !Layout::of(w as f32, (h - 1) as f32).small();
                [(w, h, true, true), (w, h - 1, false, next)]
            }),
        ) {
            ui.handle_event(WindowEvent::Resized {
                size: SizeI::new(w, h),
                scale: Scale::ONE,
            });
            ui.update();
            let _ = ui.paint(Instant::now());
            for t in [
                "Neon Highway".to_string(),
                skip_icon(),
                pause_icon(),
                mute_icon(),
            ] {
                let t = t.as_str();
                let (x, y, rw, rh) = shown(t);
                assert!(
                    rw > 0 && rh > 0 && x >= 0 && y >= 0 && x + rw <= w && y + rh <= h,
                    "{w}x{h}: {t} が見えない {:?}",
                    (x, y, rw, rh)
                );
            }
            // 設定は楽曲 / システムの 2 枠。出すときは窓の中に収まる
            for t in [
                "楽曲の設定",
                "システムの設定",
                "設定…",
                "明るさ",
                "次の次の曲から反映",
            ] {
                let (x, y, rw, rh) = shown(t);
                assert_eq!(rw > 0, settings, "{w}x{h}: {t}");
                assert!(
                    !settings || (x + rw <= w && y + rh <= h),
                    "{w}x{h}: {t} が切れる"
                );
            }
            assert_eq!(shown("次の曲").2 > 0, next, "{w}x{h}: 次の曲");
            // ジャンルの行 (「選ぶ…」) も窓の中
            if settings {
                let (x, y, rw, rh) = shown("ジャンル…");
                assert!(rw > 0 && x + rw <= w && y + rh <= h, "{w}x{h}: 選ぶ…");
            }
            // 設定を出すときも拡大波形 (svg の 1・3 番目) が潰れない
            if settings {
                let r = svg_rects();
                assert!(r[0].3 >= 24 && r[2].3 >= 24, "{w}x{h}: 波形が潰れる {r:?}");
            }
            // 最小の高さを付けるときは、波形とメーターのカードが 240 px 以上で、下のカードが切れない (上の一時停止など)
            let lay = LAYOUT.with(|l| l.get()).unwrap().get_untracked();
            if lay.viz_min {
                let card_h = viz_card_rect().3;
                assert!(
                    card_h >= VIZ_MIN_H as i32,
                    "{w}x{h}: 波形とメーター {card_h}"
                );
            }
            assert_eq!(lay, Layout::of(w as f32, h as f32));
            // 下段の中央の隙間 (4 枚なら 2・3 枚目、2 枚なら 1・2 枚目の間) は A・B の隙間と同じ位置・幅
            if settings && !lay.narrow {
                let gap = |l: (i32, i32, i32, i32), r: (i32, i32, i32, i32)| (l.0 + l.2, r.0);
                let ab = gap(card_rect("再生中"), card_rect("次の曲"));
                let (play, ops, genre) = (
                    card_rect("再生"),
                    card_rect("次の曲の操作"),
                    card_rect("楽曲の設定"),
                );
                let mid = if genre.1 == play.1 {
                    gap(ops, genre)
                } else {
                    gap(play, ops)
                };
                assert!(
                    (ab.0 - mid.0).abs() <= 1 && (ab.1 - mid.1).abs() <= 1,
                    "{w}x{h}: 中央の隙間 {ab:?} {mid:?}"
                );
                // 同じ段のカードは同じ幅
                assert!((play.2 - ops.2).abs() <= 1, "{w}x{h}: {play:?} {ops:?}");
            }
        }
    }

    /// 見出しの題からカードの矩形 (題 → 見出しの文字 → 見出しの行 → カード)
    fn card_rect(title: &str) -> (i32, i32, i32, i32) {
        with_doc(|d| {
            let mut id = d
                .nodes
                .iter()
                .find_map(|(id, n)| match &n.kind {
                    NodeKind::Text(t) if t.text == title => Some(id),
                    _ => None,
                })
                .unwrap();
            for _ in 0..3 {
                id = d.nodes[id].parent.unwrap();
            }
            let r = d.window_rect(id).unwrap();
            (r.x, r.y, r.width, r.height)
        })
    }

    /// 「選ぶ…」でジャンルのダイアログを開く
    fn open_genres(ui: &mut Ui) {
        click(ui, "ジャンル…");
        let _ = ui.paint(Instant::now());
        assert!(has_text("ジャンルを選ぶ"));
    }

    /// 系統の見出しの表示 (例 `ハウス系 2/4`)
    fn head(grp: crate::compose::Group, n: usize, of: usize) -> String {
        format!("{} {n}/{of}", grp.label())
    }

    fn supply(on: &[bool]) -> Vec<Command> {
        vec![Command::SetSupply(supply_options(on, None))]
    }

    /// テーマ: 「設定…」に選択があり、切り替えると波形などの色の表も変わる
    /// (選択肢はポップアップの窓なので、選ぶ操作そのものは実際の窓で確かめる)
    #[test]
    fn theme_row_and_palette_follow() {
        let (mut ui, _rx) = start(true);
        click(&mut ui, "設定…");
        let _ = ui.paint(Instant::now());
        assert!(has_text("テーマ") && has_text("ダーク"));
        assert!(has_text("波形の更新") && has_text("30 Hz"));
        assert_eq!(*pal(), theme::DARK);
        theme::apply(false);
        let _ = ui.paint(Instant::now());
        assert!(theme() == Theme::light() && *pal() == theme::LIGHT);
        theme::apply(true);
    }

    /// 「?」の吹き出しの地と文字は、開いたままテーマを切り替えても ui.tooltip / ui.on_tooltip に追従する
    #[test]
    fn help_bubble_follows_theme() {
        let (mut ui, _rx) = start(true);
        let b = help_buttons();
        click_at(&mut ui, b[1].0, b[1].1, Modifiers::default());
        ui.tick(Instant::now());
        ui.update();
        let _ = ui.paint(Instant::now());
        // 本文の文字の祖先で、最初に地の色を持つもの (= 吹き出し)
        let colors = || {
            with_doc(|d| {
                let (mut id, n) = d
                    .nodes
                    .iter()
                    .find(|(_, n)| {
                        matches!(&n.kind, NodeKind::Text(t) if t.text == "A: いま鳴っている曲")
                            && n.visible
                    })
                    .expect("吹き出し");
                let fg = n.computed.color;
                loop {
                    let n = &d.nodes[id];
                    if n.computed.background.a > 0.0 {
                        return (n.computed.background, fg);
                    }
                    id = n.parent.expect("地のある祖先");
                }
            })
        };
        let d = theme::DARK.ui;
        assert_eq!(colors(), (d.tooltip, d.on_tooltip));
        theme::apply(false);
        ui.update();
        let _ = ui.paint(Instant::now());
        let l = theme::LIGHT.ui;
        assert_eq!(colors(), (l.tooltip, l.on_tooltip));
        theme::apply(true);
    }

    fn genre_tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("infinity-bgm-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// 系統の見出し: 全部 ON → 押すと全部 OFF → 押すと全部 ON。一部 ON (数で分かる) で押すと全部 ON
    #[test]
    fn genre_group_heading_toggles_whole_group() {
        let (mut ui, rx) = start(false);
        let _ = sent(&rx);
        open_genres(&mut ui);
        let all = crate::compose::genres();
        let (grp, defs) = crate::compose::genres_by_group()
            .into_iter()
            .find(|(_, d)| d.len() >= 2)
            .unwrap();
        let n = defs.len();
        let in_grp = |i: usize| defs.iter().any(|d| d.id == all[i].id);
        let without: Vec<bool> = (0..all.len()).map(|i| !in_grp(i)).collect();
        click(&mut ui, &head(grp, n, n));
        assert_eq!(sent(&rx), supply(&without));
        assert!(has_text(&head(grp, 0, n)));
        click(&mut ui, &head(grp, 0, n));
        assert_eq!(sent(&rx), supply(&vec![true; all.len()]));
        // 1 つ OFF にすると一部 ON。見出しを押すと全部 ON
        click(&mut ui, defs[0].label);
        assert!(has_text(&head(grp, n - 1, n)));
        let _ = sent(&rx);
        click(&mut ui, &head(grp, n - 1, n));
        assert_eq!(sent(&rx), supply(&vec![true; all.len()]));
        // 全部 OFF は全ジャンル扱い (まとめの表示)
        assert!(has_text(&format!("全ジャンル ({})", all.len())));
    }

    /// プリセット: 保存 → 変更 → 適用で戻る。選択は変えるたびにファイルに書き、起動し直すと戻る
    #[test]
    fn genre_presets_and_restart() {
        let d = genre_tmp("presets");
        let file = genre_prefs::path(&d);
        let (mut ui, rx) = start_with(ViewOptions {
            genre_file: Some(file.clone()),
            ..opts(false)
        });
        open_genres(&mut ui);
        let all = crate::compose::genres();
        // Piano House だけ OFF にして「配信」に保存
        click(&mut ui, "Piano House");
        let saved: Vec<bool> = all.iter().map(|d| d.label != "Piano House").collect();
        let (x, y) = text_rect_middle("プリセット");
        let (lx, _) = (x - text_w("プリセット") / 2.0, y);
        click_at(&mut ui, lx + GROUP_W + 6.0 + 60.0, y, Modifiers::default());
        typed(&mut ui, "配信");
        click(&mut ui, "保存");
        assert!(has_text("「配信」に保存しました"), "名前の入力");
        // 選択を変える (Euro Beat も OFF) と、プリセットの押された見た目が外れ、まとめからも名前が消える
        click(&mut ui, "Euro Beat");
        let changed: Vec<bool> = all
            .iter()
            .map(|d| d.label != "Piano House" && d.label != "Euro Beat")
            .collect();
        let _ = sent(&rx);
        // 適用で戻る
        click(&mut ui, "配信");
        assert_eq!(sent(&rx), supply(&saved));
        assert!(
            text_starting("[配信] ").is_some(),
            "まとめに一致するプリセット"
        );
        click(&mut ui, "Euro Beat");
        // ファイル: 前回の選択とプリセット
        let p = genre_prefs::read(&file).unwrap().unwrap();
        assert_eq!(genre_prefs::toggles(&p.last).0, changed);
        assert_eq!(p.presets.len(), 1);
        assert_eq!(genre_prefs::toggles(&p.presets[0].genres).0, saved);
        // 起動し直す (ファイルを読み直す): 前回の選択が戻り、プリセットも並ぶ
        let f2 = file.clone();
        std::thread::spawn(move || {
            let prefs = genre_prefs::read(&f2).unwrap();
            let genres = genre_prefs::startup(None, &[], prefs.as_ref());
            let (mut ui, rx) = start_with(ViewOptions {
                genres: genres.clone(),
                genre_prefs: prefs.unwrap(),
                genre_file: Some(f2),
                ..opts(false)
            });
            assert_eq!(genres, changed);
            open_genres(&mut ui);
            let _ = sent(&rx);
            click(&mut ui, "配信");
            assert_eq!(sent(&rx), supply(&saved));
            // 削除
            click(&mut ui, "削除");
            assert!(has_text("「配信」を削除しました") && has_text("(プリセットはまだありません)"));
        })
        .join()
        .unwrap();
        assert!(
            genre_prefs::read(&file)
                .unwrap()
                .unwrap()
                .presets
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 書けない保存先: 保存せずに動き、エラーは下端の赤い行に 1 回
    #[test]
    fn genre_save_failure_is_reported_once() {
        let d = genre_tmp("unwritable");
        std::fs::create_dir_all(&d).unwrap();
        // ディレクトリのはずの所がファイル
        std::fs::write(d.join("file"), "").unwrap();
        let (mut ui, rx) = start_with(ViewOptions {
            genre_file: Some(d.join("file").join(genre_prefs::FILE)),
            ..opts(false)
        });
        open_genres(&mut ui);
        click(&mut ui, "Piano House");
        assert_eq!(sent(&rx).len(), 1, "エンジンには送る");
        let t0 = Instant::now();
        while text_starting("エラー: ジャンルの選択を保存できません").is_none() {
            assert!(t0.elapsed() < Duration::from_secs(30), "エラーが出ない");
            std::thread::sleep(Duration::from_millis(10));
            ui.tick(Instant::now());
            ui.update();
        }
        click(&mut ui, "Piano House");
        assert_eq!(sent(&rx).len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 位置が動かない間 (一時停止中) は、状態を取り込んでも描き直さない (同じ絵を 30 Hz で描き直さない)
    #[test]
    fn paused_decks_do_not_redraw() {
        let wave = Arc::new(Waveform {
            peaks: vec![[0.5, 0.25]; 1000],
            total_frames: 48_000 * 120,
            ..Waveform::default()
        });
        let status = move || Status {
            paused: true,
            viz: Some(engine::Viz {
                at: Instant::now(),
                decks: [
                    Some(DeckView {
                        wave: wave.clone(),
                        frame: 30.0 * SR,
                        speed: 1.0,
                        jumpy: false,
                        cues: vec![],
                    }),
                    None,
                ],
            }),
            ..fake_status()
        };
        let (tx, _rx) = mpsc::channel();
        let mut ui = Ui::new(move || {
            set_theme(Theme::dark());
            view(tx, status, fake_devices, opts(true))
        });
        ui.handle_event(WindowEvent::Resized {
            size: SizeI::new(DEFAULT_WINDOW.0 as i32, DEFAULT_WINDOW.1 as i32),
            scale: Scale::ONE,
        });
        let mut redraws = 0;
        for i in 0..12 {
            std::thread::sleep(VIZ_PERIOD + Duration::from_millis(5));
            ui.tick(Instant::now());
            ui.update();
            // 最初の数回は起動時のタイマー (フォーカスなど) の分
            if i >= 4 && ui.needs_redraw() {
                redraws += 1;
            }
            let _ = ui.paint(Instant::now());
        }
        assert_eq!(redraws, 0);
    }

    /// ジャンルのダイアログは既定の窓 960×560 に収まる (いまの 14 個は実際の配置で、30 個は見積もりで)。
    /// 見積もりは実際の折り返しより少なくない
    #[test]
    fn genre_dialog_fits_default_window() {
        let (mut ui, _rx) = start(false);
        open_genres(&mut ui);
        let groups: Vec<Vec<&str>> = crate::compose::genres_by_group()
            .iter()
            .map(|(_, d)| d.iter().map(|d| d.label).collect())
            .collect();
        // 既定の窓と、系統の行が折り返す狭い窓 (高さは足りるように)
        for (w, h) in [(960, 560), (600, 1000), (480, 1000)] {
            ui.handle_event(WindowEvent::Resized {
                size: SizeI::new(w, h),
                scale: Scale::ONE,
            });
            ui.update();
            let _ = ui.paint(Instant::now());
            let (top, bottom) = (
                shown("ジャンルを選ぶ"),
                text_starting("全部 OFF は全ジャンル扱い").unwrap(),
            );
            assert!(
                top.2 > 0 && bottom.1 + bottom.3 <= h,
                "{w}x{h}: {top:?} {bottom:?}"
            );
            // 実際の高さ (題の上 〜 注記の下 + 内外の余白)
            let real = (bottom.1 + bottom.3 - top.1) as f32 + 16.0 * 2.0 + 48.0;
            let est = dialog_h(w as f32, &groups);
            assert!(
                (real..=real + 40.0).contains(&est),
                "{w}x{h}: 実際 {real}、見積もり {est}"
            );
        }
        let est = dialog_h(960.0, &groups);
        assert!(est <= 560.0);
        // 30 個相当 (系統 7 つに 7・6・5・4・3・3・2 個、どれも長い表示名)
        let long = "Euphoric Hardstyle";
        let dummy: Vec<Vec<&str>> = [7, 6, 5, 4, 3, 3, 2].map(|n| vec![long; n]).to_vec();
        assert_eq!(dummy.iter().map(Vec::len).sum::<usize>(), 30);
        assert!(
            dialog_h(960.0, &dummy) <= 560.0,
            "{}",
            dialog_h(960.0, &dummy)
        );
        // 設定のカードのジャンルは 1 行なので、ジャンルの数に依らず 960×560 で出る
        assert!(settings_h(960.0) <= 560.0);
    }

    /// テキストの幅
    fn text_w(s: &str) -> f32 {
        with_doc(|d| {
            let id = d
                .nodes
                .iter()
                .find_map(|(id, n)| match &n.kind {
                    NodeKind::Text(t) if t.text == s => Some(id),
                    _ => None,
                })
                .unwrap();
            d.window_rect(id).unwrap().width as f32
        })
    }

    /// `prefix` で始まるテキストの見えている矩形
    fn text_starting(prefix: &str) -> Option<(i32, i32, i32, i32)> {
        with_doc(|d| {
            let id = d.nodes.iter().find_map(|(id, n)| match &n.kind {
                NodeKind::Text(t) if t.text.starts_with(prefix) && n.visible => Some(id),
                _ => None,
            })?;
            let r = d.visible_window_rect(id)?;
            Some((r.x, r.y, r.width, r.height))
        })
    }

    fn typed(ui: &mut Ui, s: &str) {
        use anti_webui::core::event::{Key, KeyEvent};
        for c in s.chars() {
            let t = c.to_string();
            ui.handle_event(WindowEvent::Key(KeyEvent {
                key: Key::Character(t.clone()),
                text: Some(t),
                modifiers: Modifiers::default(),
                pressed: true,
                repeat: false,
            }));
        }
        ui.update();
    }

    /// 窓の中の svg の矩形 (上から順)
    fn svg_rects() -> Vec<(i32, i32, i32, i32)> {
        with_doc(|d| {
            let mut v: Vec<_> = d
                .nodes
                .iter()
                .filter(|(_, n)| matches!(n.kind, NodeKind::Svg(_)) && n.visible)
                .filter_map(|(id, _)| d.window_rect(id))
                .map(|r| (r.y, r.x, r.width, r.height))
                .collect();
            v.sort();
            v
        })
    }

    fn space(ui: &mut Ui, pressed: bool) {
        use anti_webui::core::event::{Key, KeyEvent, NamedKey};
        ui.handle_event(WindowEvent::Key(KeyEvent {
            key: Key::Named(NamedKey::Space),
            text: Some(" ".into()),
            modifiers: Modifiers::default(),
            pressed,
            repeat: false,
        }));
        ui.update();
    }

    /// ポインタで (x, y) を押し、dx ずつ n 回動かして離す
    fn drag_at(ui: &mut Ui, x: f32, y: f32, dx: f32, n: usize) {
        let ev = |ui: &mut Ui, x: f32, pressed: Option<bool>| {
            let position = PointF::new(x, y);
            let modifiers = Modifiers::default();
            ui.handle_event(match pressed {
                None => WindowEvent::PointerMoved {
                    position,
                    modifiers,
                },
                Some(pressed) => WindowEvent::PointerButton {
                    position,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                    time: 0,
                },
            });
            ui.update();
        };
        ev(ui, x, None);
        ev(ui, x, Some(true));
        for i in 1..=n {
            ev(ui, x + dx * i as f32, None);
        }
        ev(ui, x + dx * n as f32, Some(false));
    }

    /// デッキ A (120 秒の曲の 30 秒目、動かせる上限 100 秒) と B がある画面。`busy` を立てるとつなぎ中
    fn start_decks(busy: Rc<Cell<bool>>) -> (Ui, mpsc::Receiver<Command>) {
        let (tx, rx) = mpsc::channel();
        let b2 = busy.clone();
        let wave = Arc::new(Waveform {
            peaks: vec![[0.5, 0.25]; 1000],
            total_frames: 48_000 * 120,
            ..Waveform::default()
        });
        let status = move || {
            let deck = |frame| DeckView {
                wave: wave.clone(),
                frame,
                speed: 1.0,
                jumpy: false,
                cues: vec![],
            };
            Status {
                viz: Some(engine::Viz {
                    at: Instant::now(),
                    decks: [Some(deck(30.0 * SR)), Some(deck(-5.0 * SR))],
                }),
                transition: b2.get().then_some(TransitionInfo {
                    kind: TransitionKind::Cut,
                    active: true,
                    waiting: false,
                    loop_bars: 0,
                    progress: 0.5,
                    starts_in: 0.0,
                    wanted: None,
                    skip: false,
                }),
                scrub_limit: 100.0 * SR,
                ..fake_status()
            }
        };
        let mut ui = Ui::new(move || {
            set_theme(Theme::dark());
            view(
                tx,
                status,
                fake_devices,
                ViewOptions {
                    viz: true,
                    volume: 0.5,
                    mute: false,
                    device: None,
                    transition: None,
                    startup_error: None,
                    mood: None,
                    display_offset: 0.0,
                    genres: vec![true; GENRES.len()],
                    genre_prefs: GenrePrefs::default(),
                    genre_file: None,
                    state_file: None,
                    theme: ThemeMode::Dark,
                    viz_rate: VizRate::Hz30,
                    settings_file: None,
                },
            )
        });
        ui.handle_event(WindowEvent::Resized {
            size: SizeI::new(880, 720),
            scale: Scale::ONE,
        });
        ui.handle_event(WindowEvent::Focused(true));
        ui.update();
        let _ = ui.paint(Instant::now());
        // 最初のフォーカス (タイマー) を回す
        ui.tick(Instant::now());
        ui.update();
        let _ = ui.paint(Instant::now());
        let _ = sent(&rx);
        (ui, rx)
    }

    /// スペース + ドラッグ: 右へ動かすと縮尺どおりの量だけ巻き戻す。スペース無し・デッキ B・つなぎ中は何もしない
    #[test]
    fn space_drag_scrubs_deck_a() {
        let busy = Rc::new(Cell::new(false));
        let (mut ui, rx) = start_decks(busy.clone());
        // 上から 拡大 A, 全体 A, 拡大 B, 全体 B
        let r = svg_rects();
        assert!(r.len() >= 4, "{r:?}");
        let (za, zb) = (r[0], r[2]);
        let (x, y) = (
            za.1 as f32 + za.2 as f32 / 2.0,
            za.0 as f32 + za.3 as f32 / 2.0,
        );
        let g = Geo {
            w: za.2 as f64,
            h: za.3 as f64,
        };
        let per = g.secs() / g.w * SR;

        // スペース無し: 何も送らない
        drag_at(&mut ui, x, y, 10.0, 5);
        assert!(sent(&rx).is_empty());
        // スペース + 右へ 100 px = 巻き戻し
        space(&mut ui, true);
        drag_at(&mut ui, x, y, 10.0, 10);
        let c = sent(&rx);
        assert_eq!(c.first(), Some(&Command::Grab));
        assert_eq!(c.last(), Some(&Command::Release));
        let total: f64 = c
            .iter()
            .filter_map(|c| match c {
                Command::ScrubBy(f) => Some(*f),
                _ => None,
            })
            .sum();
        assert!(
            (total + 100.0 * per).abs() < 1.0,
            "{total} {}",
            -100.0 * per
        );
        // 左へは早送り。上限 (scrub_limit) で止まる
        drag_at(&mut ui, x, y, -200.0, 20);
        let total: f64 = sent(&rx)
            .iter()
            .filter_map(|c| match c {
                Command::ScrubBy(f) => Some(*f),
                _ => None,
            })
            .sum();
        assert!((total - 70.0 * SR).abs() < 1.0, "{total}");
        // デッキ B は何もしない
        drag_at(&mut ui, x, zb.0 as f32 + zb.3 as f32 / 2.0, 10.0, 5);
        assert!(sent(&rx).is_empty());
        // つなぎ中は断ってメッセージを出す
        busy.set(true);
        // テキスト (busy を含む) は 4 Hz で取り込む。つなぎの表示が変わるまで待つ (固定の時間ではなく。高負荷でも安定するように)
        let t0 = Instant::now();
        while !has_text("つなぎ: カット 進行中 50%") {
            assert!(
                t0.elapsed() < Duration::from_secs(30),
                "つなぎの表示が変わらない"
            );
            std::thread::sleep(Duration::from_millis(10));
            ui.tick(Instant::now());
            ui.update();
        }
        drag_at(&mut ui, x, y, 10.0, 5);
        let c = sent(&rx);
        assert!(c.is_empty(), "{c:?}");
        assert!(has_text("つなぎ中・スキップ待ちはシークできません"));
        space(&mut ui, false);
        // スペース単押しは、フォーカスのあるボタン (押した直後の一時停止) を押さない
        click(&mut ui, &pause_icon());
        assert_eq!(sent(&rx), vec![Command::SetPaused(true)]);
        space(&mut ui, true);
        space(&mut ui, false);
        assert!(sent(&rx).is_empty());
    }

    /// (x, y) を押して離す (修飾キー付き)
    fn click_at(ui: &mut Ui, x: f32, y: f32, modifiers: Modifiers) {
        let position = PointF::new(x, y);
        ui.handle_event(WindowEvent::PointerMoved {
            position,
            modifiers,
        });
        for pressed in [true, false] {
            ui.handle_event(WindowEvent::PointerButton {
                position,
                button: PointerButton::Primary,
                pressed,
                modifiers,
                time: 0,
            });
        }
        ui.update();
    }

    /// Shift + クリック: 全体波形 A の位置へ飛ぶ (上限で止める)。Shift 無し・全体波形 B・つなぎ中は飛ばない
    #[test]
    fn shift_click_seeks_overview_a() {
        let busy = Rc::new(Cell::new(false));
        let (mut ui, rx) = start_decks(busy.clone());
        let r = svg_rects();
        let (oa, ob) = (r[1], r[3]);
        let y = oa.0 as f32 + oa.3 as f32 / 2.0;
        let x_at = |f: f32| oa.1 as f32 + oa.2 as f32 * f;
        let shift = Modifiers::default().with_shift();
        // 1 px あたりの曲のフレーム (120 秒の曲)
        let per = 120.0 * SR / oa.2 as f64;
        let seeks = |rx: &mpsc::Receiver<Command>| -> Vec<f64> {
            sent(rx)
                .iter()
                .filter_map(|c| match c {
                    Command::SeekTo(f) => Some(*f),
                    _ => None,
                })
                .collect()
        };

        click_at(&mut ui, x_at(0.25), y, Modifiers::default());
        assert!(sent(&rx).is_empty(), "Shift 無しでは何もしない");
        click_at(&mut ui, x_at(0.25), y, shift);
        let s = seeks(&rx);
        assert!(s.len() == 1 && (s[0] - 30.0 * SR).abs() <= per, "{s:?}");
        // 上限 (100 秒) より先は上限
        click_at(&mut ui, x_at(0.95), y, shift);
        assert_eq!(seeks(&rx), vec![100.0 * SR]);
        // 全体波形 B は対象外
        click_at(&mut ui, x_at(0.5), ob.0 as f32 + ob.3 as f32 / 2.0, shift);
        assert!(sent(&rx).is_empty());
        // つなぎ中は断ってメッセージを出す
        busy.set(true);
        let t0 = Instant::now();
        while !has_text("つなぎ: カット 進行中 50%") {
            assert!(t0.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(10));
            ui.tick(Instant::now());
            ui.update();
        }
        click_at(&mut ui, x_at(0.25), y, shift);
        assert!(sent(&rx).is_empty());
        assert!(has_text("つなぎ中・スキップ待ちはシークできません"));
    }

    #[test]
    fn seek_frame_clamps() {
        let total = 48_000 * 120;
        assert_eq!(seek_frame(0.5, total, 1e9), 60.0 * SR);
        assert_eq!(seek_frame(0.9, total, 50.0 * SR), 50.0 * SR);
        assert_eq!(seek_frame(-0.1, total, 1e9), 0.0);
        assert_eq!(seek_frame(1.5, total, 1e9), 120.0 * SR);
        // 上限が無い (曲が無い) ときは曲頭
        assert_eq!(seek_frame(0.5, total, 0.0), 0.0);
    }

    /// `--no-viz` は畳んだ状態で始まる (何も送らない)。見出しを押すと開き、もう一度押すと畳む
    #[test]
    fn viz_fold_by_heading() {
        let (mut ui, rx) = start(false);
        assert!(sent(&rx).is_empty());
        let closed = icon_char(icons::ARROW_RIGHT);
        assert!(has_text(&closed) && svg_rects().is_empty());
        click(&mut ui, "波形とメーター");
        let _ = ui.paint(Instant::now());
        assert_eq!(sent(&rx), vec![Command::SetVisualizer(true)]);
        assert!(has_text(&icon_char(icons::ARROW_DROP_DOWN)) && svg_rects().len() == 4);
        click(&mut ui, &icon_char(icons::ARROW_DROP_DOWN));
        let _ = ui.paint(Instant::now());
        assert_eq!(sent(&rx), vec![Command::SetVisualizer(false)]);
        assert!(svg_rects().is_empty());
    }

    #[test]
    fn all_genres_off_means_all() {
        assert!(
            supply_options(&[false; GENRES.len()], None)
                .genres
                .is_empty()
        );
        assert_eq!(
            supply_options(&[true; GENRES.len()], None).genres.len(),
            GENRES.len()
        );
        assert_eq!(
            supply_options(&GENRES.map(|g| g == Genre::Eurobeat), None).genres,
            vec![Genre::Eurobeat.id()]
        );
    }

    #[test]
    fn supplier_follows_genres() {
        let mut sup = supplier(1, vec![], vec![]);
        let house = SupplyOptions {
            genres: vec![Genre::PianoHouse.id()],
            after: None,
            mood: None,
        };
        for _ in 0..3 {
            assert_eq!(sup(&house).unwrap().genre, Genre::PianoHouse.id());
        }
        // 毎回違う曲になる
        let all = SupplyOptions::default();
        assert_ne!(sup(&all).unwrap().to_yaml(), sup(&all).unwrap().to_yaml());
    }

    /// 再開の履歴 (前回までに鳴った曲) を覚えて、それと同じ曲は作らない (選び直す)
    #[test]
    fn supplier_avoids_resumed_history() {
        let house = SupplyOptions {
            genres: vec![Genre::PianoHouse.id()],
            after: None,
            mood: None,
        };
        let first = supplier(3, vec![], vec![])(&house).unwrap();
        let d = std::env::temp_dir().join(format!("infinity-bgm-history-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("20261211-000000Z-001_A.yaml");
        std::fs::write(&p, first.to_yaml().unwrap()).unwrap();
        let next = supplier(3, vec![], vec![p, d.join("missing.yaml")])(&house).unwrap();
        assert_ne!(next.to_yaml(), first.to_yaml());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn deck_geometry() {
        let mut d = DeckView {
            wave: Arc::new(Waveform {
                peaks: vec![[0.5, 0.25]; 1000],
                total_frames: 512_000,
                beats: (0..100).map(|i| i * 24_000).collect(),
                ..Waveform::default()
            }),
            frame: 240_000.0,
            speed: 1.0,
            jumpy: false,
            cues: vec![],
        };
        // 既定の幅 (790 px = 14 秒): 現在位置が中央。速度が上がると同じ時間に多くのフレームが入る
        let g = Geo { w: 790.0, h: 60.0 };
        assert!((g.secs() - 14.0).abs() < 1e-9 && g.col() == COL);
        assert_eq!(deck_x(&d, d.frame, g), g.w / 2.0);
        assert!((deck_x(&d, d.frame + 7.0 * SR, g) - g.w).abs() < 1e-9);
        assert!((deck_frame(&d, deck_x(&d, 123_456.0, g), g) - 123_456.0).abs() < 1e-6);
        // 拍の線は可視範囲 (中央 ± 7 秒 = ±336000 フレーム) の分だけ
        let lines = |d: &DeckView, g: Geo| {
            deck_grid(d, g)
                .elements()
                .iter()
                .filter(|e| matches!(e, svg::kurbo::PathEl::MoveTo(_)))
                .count()
        };
        // 小節頭は 1 つ、それ以外の拍は上下 2 つの矩形
        assert_eq!(lines(&d, g), 2 * 25); // 0〜576000 のうち 0〜24 拍目 (曲頭から)
        d.speed = 0.5;
        assert_eq!(lines(&d, g), 2 * 15); // 72000〜408000: 3〜17 拍目
        // 塗りは列ごとに上下 1 点ずつ + 始点・折り返し点・閉じ。列は曲の時間の格子 (約 COL px) で、可視範囲 +1 列
        let n = deck_envelope(&d, 0, g).elements().len();
        let cols = deck_columns(&d, 0, g);
        assert_eq!(n, 2 * cols.len() + 3);
        let col = deck_col_frames(&d, g) / frames_per_px(&d, g);
        assert!((COL..4.5).contains(&col), "{col}");
        assert!(cols.len().abs_diff((g.w / col).ceil() as usize) <= 1);
        let w = over_envelope(&d.wave, g.w, OVER_H);
        assert_eq!(w.elements().len(), 2 * g.w as usize + 3);
        assert_eq!(over_x(&d.wave, -10.0, g.w), 0.0);
        assert_eq!(over_x(&d.wave, 1e9, 300.0), 300.0);
        d.speed = 1.0;

        // 幅に追従: 縮尺 (px / 秒) を保ったまま見える時間が伸び縮みする。
        // 1354 px (24 秒) より広いと縮尺の方を細かくし、列の幅 3 px と列数の上限を守る
        for (w, secs) in [
            (400.0, 7.09),
            (1200.0, 21.27),
            (1600.0, 24.0),
            (3840.0, 24.0),
        ] {
            let g = Geo { w, h: 100.0 };
            assert!((g.secs() - secs).abs() < 0.01, "{w}: {}", g.secs());
            assert_eq!(deck_x(&d, d.frame, g), w / 2.0);
            assert!((deck_x(&d, d.frame + g.secs() / 2.0 * SR, g) - w).abs() < 1e-6);
            assert!((deck_frame(&d, 0.0, g) - (d.frame - g.secs() / 2.0 * SR)).abs() < 1e-6);
            let cols = (deck_envelope(&d, 0, g).elements().len() - 3) / 2;
            assert!(cols <= MAX_COLS && g.col() >= COL, "{w}: {cols}");
            // 塗りは曲の範囲のうち見えている部分を覆う (曲の外は描かない)
            let pts = deck_envelope(&d, 0, g);
            let xs: Vec<f64> = pts
                .elements()
                .iter()
                .filter_map(|e| e.end_point())
                .map(|p| p.x)
                .collect();
            let (x0, x1) = (deck_x(&d, 0.0, g).max(0.0), deck_x(&d, 512_000.0, g).min(w));
            let (lo, hi) = (
                xs.iter().cloned().fold(f64::MAX, f64::min),
                xs.iter().cloned().fold(f64::MIN, f64::max),
            );
            assert!(
                lo <= x0 + 1e-6 && hi >= x1 - 1e-6,
                "{w}: {lo}..{hi} / {x0}..{x1}"
            );
            let span = (hi - lo) / cols as f64 / g.col();
            assert!((0.9..1.5).contains(&span), "{w}: 列の幅 {span}");
            let over = (over_envelope(&d.wave, w, OVER_H).elements().len() - 3) / 2;
            assert_eq!(over, (w as usize).min(MAX_OVER_COLS));
            // 拍の線は可視範囲の拍の数だけ (拍は 24000 フレームごと、0 拍目から)
            let (lo, hi) = (deck_frame(&d, 0.0, g), deck_frame(&d, w, g));
            let beats = (0..100)
                .filter(|i| (lo..=hi).contains(&(*i as f64 * 24_000.0)))
                .count();
            assert_eq!(lines(&d, g), 2 * beats, "{w}");
        }
        // 大きさがまだ無い (0×0) ときは空
        assert_eq!(deck_envelope(&d, 0, Geo::default()).elements().len(), 3);
    }

    #[test]
    fn texts() {
        let t = TransitionInfo {
            kind: TransitionKind::EchoOut,
            active: false,
            waiting: false,
            loop_bars: 0,
            progress: 0.0,
            starts_in: 12.4,
            wanted: None,
            skip: false,
        };
        assert_eq!(
            transition_text(Some(&t), 0, false).0,
            "次は エコーアウト · 開始まで 12 秒"
        );
        let a = TransitionInfo {
            active: true,
            progress: 0.426,
            ..t
        };
        assert_eq!(
            transition_text(Some(&a), 0, false),
            ("エコーアウト 進行中 43%".into(), 0.43)
        );
        assert_eq!(transition_text(None, 3, false).0, "予定なし (完了 3 回)");
        let r = TransitionInfo {
            kind: TransitionKind::Roll,
            loop_bars: 4,
            ..a
        };
        assert_eq!(
            transition_text(Some(&r), 0, false).0,
            "ロール 4 小節 進行中 43%"
        );
        let w = TransitionInfo { waiting: true, ..r };
        assert_eq!(
            transition_text(Some(&w), 0, false).0,
            "次の曲待ち (4 小節ループで延長中)"
        );
        // スキップ: 指定の種類が成立しないときは代わりの種類と分かる。次の曲待ちもその旨を出す
        let k = TransitionInfo {
            kind: TransitionKind::ReverbOut,
            wanted: Some(TransitionKind::LongMix),
            skip: true,
            ..t
        };
        assert_eq!(
            transition_text(Some(&k), 0, false).0,
            "スキップ: 次は リバーブアウト (ロングミックスの代わり) · 開始まで 12 秒"
        );
        assert_eq!(
            transition_text(None, 3, true).0,
            "スキップ: 次の曲のレンダリング待ち (届き次第つなぐ)"
        );
        // 次の曲のカードの下端: つなぎの最中 (橙) > レンダリング中 (紫) > つなぎの予定 (ゲージは空)
        let st = |tr: Option<TransitionInfo>, rendering: bool| Status {
            transition: tr,
            rendering: rendering.then(|| ("x".into(), Genre::PeakTime.id(), 0.4)),
            ..Status::default()
        };
        assert_eq!(
            next_foot(&st(Some(a), true)),
            ("つなぎ: エコーアウト 進行中 43%".into(), 0.43, true)
        );
        assert_eq!(
            next_foot(&st(Some(w), true)),
            ("レンダリング中 40% · ループで延長中".into(), 0.4, false)
        );
        assert_eq!(
            next_foot(&st(Some(t), false)),
            (
                "つなぎ: 次は エコーアウト · 開始まで 12 秒".into(),
                0.0,
                true
            )
        );
        assert_eq!(next_foot(&st(None, false)).0, "作曲中");
        let stopped = Status {
            stopped: true,
            ..st(None, true)
        };
        assert!(next_foot(&stopped).0.starts_with("停止中"));
        assert_eq!(mmss(125.9), "2:05");
        assert_eq!(meter_unit(1.0), 1.0);
        assert_eq!(meter_unit(0.0), 0.0);
        assert_eq!(meter_unit(0.001), 0.0); // -60 dB
        let d = device_options(&fake_devices().unwrap());
        assert_eq!(d[0], (None, "OS の既定 (内蔵スピーカー)".into()));
        assert_eq!(d[2], (Some("USB DAC".into()), "USB DAC".into()));
    }

    /// 明るさ: 設定の行があり、供給設定にジャンルと一緒に入る。曲情報に明るさスコアが出る
    /// (選択肢をポインタで選ぶ操作はこの試験の仕組みでは開いた一覧を押せないので見ていない)
    #[test]
    fn mood_row_and_meta() {
        let (mut ui, rx) = start(true);
        assert!(has_text("明るさ") && has_text("おまかせ"));
        let _ = sent(&rx);
        // 「おまかせ」のチェック (値の表示と同じ文字なので下の方) を外すとスライダーの段階 (初めは中間 = 3)、付けるとおまかせ
        let auto_box = || {
            with_doc(|d| {
                d.nodes
                    .iter()
                    .filter_map(|(id, n)| match &n.kind {
                        NodeKind::Text(t) if t.text == "おまかせ" => d.window_rect(id),
                        _ => None,
                    })
                    .max_by_key(|r| r.y)
                    .map(|r| (r.x as f32 + 4.0, r.y as f32 + r.height as f32 / 2.0))
                    .unwrap()
            })
        };
        let all = |m| supply_options(&vec![true; GENRES.len()], m);
        let (x, y) = auto_box();
        click_at(&mut ui, x, y, Modifiers::default());
        assert_eq!(sent(&rx), vec![Command::SetSupply(all(Some(0)))]);
        let _ = ui.paint(Instant::now());
        assert!(has_text("0"));
        let (x, y) = auto_box();
        click_at(&mut ui, x, y, Modifiers::default());
        assert_eq!(sent(&rx), vec![Command::SetSupply(all(None))]);
        let o = supply_options(&GENRES.map(|g| g != Genre::PianoHouse), Some(2));
        assert_eq!((o.genres.len(), o.mood), (GENRES.len() - 1, Some(2)));
        let t = TrackStatus {
            mood: Some(crate::score::MoodInfo {
                setting: Some(2),
                brightness: 1.74,
            }),
            ..fake_status().current.unwrap()
        };
        assert_eq!(TrackView::new(Some(&t), "").meta, "A minor · 明るさ +1.7");
        // 伸縮しているときは実際のテンポと倍率
        let t = TrackStatus {
            bpm: 138.0 * 1.031,
            speed: 1.031,
            ..fake_status().current.unwrap()
        };
        assert_eq!(TrackView::new(Some(&t), "").tempo, "142.3 bpm (+3.10%)");
    }

    /// スクロールしても、同じ曲の位置の列は同じ高さ (区切りは曲の時間に固定)。列は再生位置に応じて小数 px で動く
    #[test]
    fn deck_columns_do_not_shimmer_while_scrolling() {
        // 鋭い山の並んだ波形 (区切りがずれると高さが変わる)
        let peaks: Vec<[f32; 2]> = (0..20_000)
            .map(|i| {
                let v = ((i * 7919) % 97) as f32 / 97.0;
                [v, v * 0.5]
            })
            .collect();
        let wave = Arc::new(Waveform {
            total_frames: (peaks.len() * WAVE_STEP) as u64,
            peaks,
            ..Waveform::default()
        });
        for (w, speed) in [(790.0, 1.0), (1600.0, 1.07), (430.0, 0.93)] {
            let g = Geo { w, h: 120.0 };
            let mut seen = std::collections::HashMap::new();
            let mut prev: Option<Vec<(i64, f64, f32)>> = None;
            for n in 0..90 {
                // 30 Hz の描画で 1 フレームずつ進む (列幅の整数倍にならない量)
                let d = DeckView {
                    wave: wave.clone(),
                    frame: 60.0 * SR + n as f64 * SR / 30.0 * speed + 0.37,
                    speed,
                    jumpy: false,
                    cues: vec![],
                };
                let cols = deck_columns(&d, 0, g);
                assert!(cols.len() as f64 >= 0.7 * w / g.col(), "{}", cols.len());
                for &(k, x, a) in &cols {
                    for band in 0..2 {
                        let a = if band == 0 {
                            a
                        } else {
                            deck_columns(&d, 1, g)[(k - cols[0].0) as usize].2
                        };
                        let old = *seen.entry((k, band)).or_insert(a);
                        assert_eq!(old, a, "列 {k} の高さが変わった");
                    }
                    let per = deck_col_frames(&d, g);
                    assert!((x - deck_x(&d, (k as f64 + 0.5) * per, g)).abs() < 1e-9);
                }
                // 同じ列は 1 フレームの経過時間ぶん (小数 px) 左へ動く
                if let Some(p) = &prev {
                    let dx = -g.w / g.secs() / 30.0;
                    for (k, x, _) in &cols {
                        if let Some(q) = p.iter().find(|q| q.0 == *k) {
                            assert!((x - q.1 - dx).abs() < 1e-6, "{} {}", x - q.1, dx);
                        }
                    }
                }
                prev = Some(cols);
            }
        }
    }
}
