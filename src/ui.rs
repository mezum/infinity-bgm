//! GUI (AntiWebUI)。配信の横に置いておく小さな操作・表示ウィンドウ。
//!
//! - エンジンとは [`Command`] の送信と [`Engine::status`] (約 20 Hz で更新) の読み出しだけでやり取りする
//! - 状態の取り込みは UI スレッドのタイマー 1 本 ([`poll`])。可視化 ON で 15 Hz、OFF で 4 Hz。
//!   テキストは 4 Hz に間引き、値が変わった signal だけ set する (AntiWebUI は変化があったときだけ描く)
//! - 再生位置・進捗のバーは `progress_bar` (200 ms のアニメ付き) を使わず素の div
//! - 窓が隠れている間 (macOS の occlusionState) は AntiWebUI 側が描画しない
#![allow(unknown_lints, float_literal_f32_fallback)]

use crate::dj::{TransitionInfo, TransitionKind};
use crate::engine::{self, Command, Config, Engine, NULL_DEVICE, Status, Supplier, TrackStatus};
use crate::score::{Genre, Score};
use anti_webui::prelude::svg::kurbo::BezPath;
use anti_webui::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Duration;

/// 可視化 ON のときの取り込み周期 (15 Hz)
const VIZ_PERIOD: Duration = Duration::from_millis(66);
/// 可視化 OFF のときの取り込み周期 (4 Hz)。テキストは常にこの頻度
const TEXT_PERIOD: Duration = Duration::from_millis(250);
/// 可視化 ON のとき、テキストを更新するのは何回に 1 回か
const TEXT_EVERY: u32 = 4;
const BANDS: usize = 32;
const WAVE_W: f32 = 440.0;
const WAVE_H: f32 = 64.0;
const METER_H: f32 = 96.0;

/// GUI に出すジャンルの順番と表示名
pub const GENRES: [(Genre, &str); 5] = [
    (Genre::House, "House"),
    (Genre::Trance, "Trance"),
    (Genre::Edm, "EDM"),
    (Genre::Eurobeat, "Euro Beat"),
    (Genre::Chiptune, "Chiptune"),
];

fn genre_name(g: Genre) -> &'static str {
    GENRES.iter().find(|(x, _)| *x == g).map_or("?", |(_, n)| n)
}

fn kind_label(k: TransitionKind) -> &'static str {
    match k {
        TransitionKind::Cut => "カット",
        TransitionKind::LongMix => "ロングミックス",
        TransitionKind::FilterSweep => "フィルタースイープ",
        TransitionKind::EchoOut => "エコーアウト",
        TransitionKind::ReverbOut => "リバーブアウト",
        TransitionKind::Scratch => "スクラッチ",
        TransitionKind::Roll => "ロール",
    }
}

// ---------------------------------------------------------------------------
// 曲の供給 (仮実装)
// ---------------------------------------------------------------------------

/// 曲の供給関数。**仮実装**: examples/*.yaml を巡回し、有効なジャンルの譜面を返す
/// (合うものが無ければジャンルを無視して巡回)。
///
/// TODO(compose): 作曲モジュールのマージ後、ここを `compose::generate(genre, seed, ..)` に差し替える。
/// `opts.genres` (空なら全ジャンル) から 1 つ選び、seed を進めて生成した Score を返せばよい。
pub fn supplier() -> Supplier {
    let dir = ["examples", concat!(env!("CARGO_MANIFEST_DIR"), "/examples")]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.is_dir())
        .unwrap_or_default();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
        .collect();
    files.sort();
    let scores: Vec<Score> = files
        .iter()
        .filter_map(|p| {
            let s = std::fs::read_to_string(p).map_err(|e| e.to_string());
            match s.and_then(|t| Score::from_yaml(&t).map_err(|e| e.to_string())) {
                Ok(s) => Some(s),
                Err(e) => {
                    eprintln!("{}: {e}", p.display());
                    None
                }
            }
        })
        .collect();
    let mut i = 0;
    Box::new(move |opts| {
        if scores.is_empty() {
            return Err(format!("{} に譜面がありません", dir.display()));
        }
        let n = scores.len();
        let ok = |s: &Score| opts.genres.is_empty() || opts.genres.contains(&s.genre);
        let pick = (0..n)
            .map(|k| (i + k) % n)
            .find(|&j| ok(&scores[j]))
            .unwrap_or(i % n);
        i = pick + 1;
        Ok(scores[pick].clone())
    })
}

/// ジャンルの ON/OFF → 供給設定。全 OFF は空 (= 全ジャンル扱い)
pub fn supply_options(on: &[bool; 5]) -> engine::SupplyOptions {
    engine::SupplyOptions {
        genres: GENRES
            .iter()
            .zip(on)
            .filter(|(_, on)| **on)
            .map(|((g, _), _)| *g)
            .collect(),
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
    /// BPM・キー
    meta: String,
    /// セクション・小節
    place: String,
    /// 経過 / 全長
    time: String,
    /// 再生位置 (0〜1、1/1000 に丸める)
    pos: f32,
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
            genre: genre_name(t.genre).into(),
            meta: format!("{:.0} BPM · {}", t.bpm, t.key),
            place: format!("{} · {} 小節目", t.section.as_deref().unwrap_or("-"), t.bar),
            time: format!("{} / {}", mmss(t.position), mmss(t.length)),
            pos: quant(t.position / t.length.max(1e-9), 1000.0),
        }
    }
}

fn quant(x: f64, steps: f64) -> f32 {
    ((x.clamp(0.0, 1.0) * steps).round() / steps) as f32
}

/// トランジションの表示 (文, 進捗 0〜1)
fn transition_text(t: Option<&TransitionInfo>, done: u64) -> (String, f32) {
    let Some(t) = t else {
        return (format!("予定なし (完了 {done} 回)"), 0.0);
    };
    let name = kind_label(t.kind);
    let p = quant(t.progress as f64, 100.0);
    match (t.active, t.waiting) {
        (true, true) => (format!("{name}: 次の曲待ち (ループで延長中)"), p),
        (true, false) => (format!("{name} 進行中 {:.0}%", p * 100.0), p),
        _ => (
            format!("次は {name} · 開始まで {:.0} 秒", t.starts_in.max(0.0)),
            0.0,
        ),
    }
}

/// 次の曲のレンダリング状況 (文, 進捗 0〜1)
fn render_text(s: &Status) -> (String, f32) {
    match (&s.rendering, &s.next) {
        (Some((t, p)), _) => (
            format!("レンダリング中 {:.0}% · {t}", p * 100.0),
            quant(*p as f64, 100.0),
        ),
        (None, Some(_)) => ("レンダリング完了".into(), 1.0),
        (None, None) => ("待機中".into(), 0.0),
    }
}

fn load_text(s: &Status) -> String {
    format!(
        "CPU 目安 レンダリング {:.1}% · ミキサー {:.1}% │ アンダーラン {} · xrun {} │ 出力 {} ({} Hz)",
        s.render_cpu * 100.0,
        s.mixer_cpu * 100.0,
        s.underruns,
        s.xruns,
        s.device,
        s.sample_rate
    )
}

/// リニア振幅 → メーターの高さ (-60〜0 dBFS を 0〜1、1/200 に丸める)
fn meter_unit(x: f32) -> f32 {
    quant(((20.0 * (x + 1e-9).log10() + 60.0) / 60.0) as f64, 200.0)
}

/// スペクトラムの dBFS → 高さ (-70〜-10 dBFS を 0〜1)
fn spectrum_unit(db: f32) -> f32 {
    quant(((db + 70.0) / 60.0) as f64, 100.0)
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
    meta: Signal<String>,
    place: Signal<String>,
    time: Signal<String>,
    pos: Signal<f32>,
}

impl TrackSignals {
    fn new(empty: &str) -> TrackSignals {
        let v = TrackView::new(None, empty);
        TrackSignals {
            title: signal(v.title),
            genre: signal(v.genre),
            meta: signal(v.meta),
            place: signal(v.place),
            time: signal(v.time),
            pos: signal(v.pos),
        }
    }

    fn set(&self, v: TrackView) {
        set_if(self.title, v.title);
        set_if(self.genre, v.genre);
        set_if(self.meta, v.meta);
        set_if(self.place, v.place);
        set_if(self.time, v.time);
        set_if(self.pos, v.pos);
    }
}

/// エンジンの状態を映す signal 一式
#[derive(Clone, Copy)]
struct Sigs {
    cur: TrackSignals,
    next: TrackSignals,
    render: Signal<(String, f32)>,
    transition: Signal<(String, f32)>,
    paused: Signal<bool>,
    queued: Signal<usize>,
    load: Signal<String>,
    error: Signal<Option<String>>,
    viz: Signal<bool>,
    /// peak L, peak R, rms L, rms R (0〜1)
    level: Signal<[f32; 4]>,
    spectrum: Signal<[f32; BANDS]>,
    wave: Signal<Vec<f32>>,
}

impl Sigs {
    fn new(viz: bool) -> Sigs {
        Sigs {
            cur: TrackSignals::new("(準備中)"),
            next: TrackSignals::new("(未定)"),
            render: signal((String::new(), 0.0)),
            transition: signal((String::new(), 0.0)),
            paused: signal(false),
            queued: signal(0),
            load: signal(String::new()),
            error: signal(None),
            viz: signal(viz),
            level: signal([0.0; 4]),
            spectrum: signal([0.0; BANDS]),
            wave: signal(vec![0.0; 256]),
        }
    }

    fn update_text(&self, s: &Status, startup_error: &Option<String>) {
        self.cur.set(TrackView::new(s.current.as_ref(), "(準備中)"));
        self.next.set(TrackView::new(s.next.as_ref(), "(未定)"));
        set_if(self.render, render_text(s));
        set_if(
            self.transition,
            transition_text(s.transition.as_ref(), s.transitions),
        );
        set_if(self.paused, s.paused);
        set_if(self.queued, s.queued);
        set_if(self.load, load_text(s));
        set_if(
            self.error,
            s.error.clone().or_else(|| startup_error.clone()),
        );
    }

    fn update_viz(&self, s: &Status) {
        set_if(
            self.level,
            [
                meter_unit(s.peak[0]),
                meter_unit(s.peak[1]),
                meter_unit(s.rms[0]),
                meter_unit(s.rms[1]),
            ],
        );
        if let Some(v) = &s.viz {
            let mut spec = [0.0; BANDS];
            for (o, db) in spec.iter_mut().zip(&v.spectrum) {
                *o = spectrum_unit(*db);
            }
            set_if(self.spectrum, spec);
            // 波形は音量適用後なので、小音量でも形が見えるよう最大 100 倍まで自動で拡大する
            let max = v.wave.iter().fold(0f32, |m, x| m.max(x.abs()));
            let gain = if max > 1e-4 {
                (0.9 / max).min(100.0)
            } else {
                1.0
            };
            set_if(
                self.wave,
                v.wave
                    .iter()
                    .map(|x| quant((x * gain) as f64 * 0.5 + 0.5, 128.0))
                    .collect(),
            );
        }
    }
}

/// 状態の取り込み。UI スレッドのタイマーで自分を張り直す
fn poll(status: Rc<dyn Fn() -> Status>, s: Sigs, startup_error: Rc<Option<String>>, tick: u32) {
    let viz = s.viz.get_untracked();
    let st = status();
    if viz {
        s.update_viz(&st);
    }
    if !viz || tick.is_multiple_of(TEXT_EVERY) {
        s.update_text(&st, &startup_error);
    }
    let period = if viz { VIZ_PERIOD } else { TEXT_PERIOD };
    set_timeout(period, move || {
        poll(status, s, startup_error, tick.wrapping_add(1))
    });
}

// ---------------------------------------------------------------------------
// 部品
// ---------------------------------------------------------------------------

const BAR_BG: Color = rgb(0x262c36);

/// 横向きの進行バー (アニメ無し)
fn hbar(v: impl Fn() -> f32 + 'static, color: Color, h: f32) -> Div {
    div()
        .w_full()
        .h(h)
        .rounded(h / 2.0)
        .bg(BAR_BG)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .bg(color)
                .dyn_style(move |s| s.w(pct(v().clamp(0.0, 1.0) * 100.0))),
        )
}

/// 1 行に収めるテキスト (はみ出しは切る)
fn line(t: impl IntoTextSource, size: f32) -> Div {
    div()
        .min_w(0.0)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(size)
        .child(text(t))
}

fn muted(t: impl IntoTextSource) -> Div {
    line(t, 12.0).dyn_style(|s| s.text_color(theme().text_muted))
}

/// ジャンルのバッジ (曲が無いときは出さない)
fn genre_badge(g: Signal<String>) -> View {
    dyn_view(move || {
        let g = g.get();
        if g.is_empty() { div() } else { badge(g) }
    })
}

fn section(title: &str) -> Div {
    card().gap(6.0).p(10.0).min_w(0.0).child(
        div()
            .text_size(11.0)
            .font_weight(FontWeight::SEMIBOLD)
            .dyn_style(|s| s.text_color(theme().text_muted))
            .child(text(title.to_string())),
    )
}

/// L/R の縦メーター。外側が peak (暗い色)、内側が RMS (明るい色)
fn meter(level: Signal<[f32; 4]>, ch: usize) -> Div {
    div()
        .w(10.0)
        .h(METER_H)
        .bg(BAR_BG)
        .flex()
        .flex_col()
        .justify_end()
        .child(
            div()
                .w_full()
                .bg(rgb(0x1f6f3a))
                .flex()
                .flex_col()
                .justify_end()
                .dyn_style(move |s| s.h(pct(level.get()[ch] * 100.0)))
                .child(div().w_full().bg(rgb(0x3fb950)).dyn_style(move |s| {
                    let l = level.get();
                    s.h(pct((l[ch + 2] / l[ch].max(1e-6)).min(1.0) * 100.0))
                })),
        )
}

fn viz_panel(s: Sigs) -> Div {
    let spectrum = div()
        .flex()
        .flex_row()
        .items_end()
        .gap(2.0)
        .h(METER_H)
        .children((0..BANDS).map(move |i| {
            div()
                .w(9.0)
                .bg(rgb(0x388bfd))
                .dyn_style(move |st| st.h(pct(s.spectrum.with(|v| v[i]) * 100.0)))
        }));
    let wave = svg()
        .w(WAVE_W)
        .h(WAVE_H)
        .view_box(0.0, 0.0, WAVE_W, WAVE_H)
        .bg(rgb(0x0d1117))
        .child(
            svg::path(move || {
                s.wave.with(|w| {
                    let mut p = BezPath::new();
                    let (wf, hf) = (WAVE_W as f64, WAVE_H as f64);
                    for (i, v) in w.iter().enumerate() {
                        let pt = (
                            i as f64 * wf / (w.len().max(2) - 1) as f64,
                            hf * (1.0 - *v as f64),
                        );
                        if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
                    }
                    p
                })
            })
            .stroke(rgb(0xd29922))
            .stroke_width(1.2)
            .fill_none(),
        );
    div()
        .flex()
        .flex_col()
        .gap(8.0)
        .child(
            div()
                .flex()
                .flex_row()
                .gap(4.0)
                .items_end()
                .child(meter(s.level, 0))
                .child(meter(s.level, 1))
                .child(div().w(10.0))
                .child(spectrum),
        )
        .child(wave)
        .child(muted(
            "メーター 暗 = peak / 明 = RMS (-60〜0 dB) · 40 Hz〜20 kHz · 波形は自動拡大",
        ))
}

// ---------------------------------------------------------------------------
// 画面
// ---------------------------------------------------------------------------

/// 画面の初期値
pub struct ViewOptions {
    pub viz: bool,
    pub volume: f32,
    pub device: Option<String>,
    /// 起動時のエラー (エンジンのエラーが無いときに表示する)
    pub startup_error: Option<String>,
}

/// コマンドの送信口 (エンジンが止まっていても UI は落とさない)
type Send = Rc<dyn Fn(Command)>;

/// 画面全体。`tx` にコマンドを送り、`status` で状態を読む。`devices` は出力デバイスの列挙。
/// Div は 1 つ数 KB あるので、カードごとに関数を分けてスタックを小さく保つ
fn view(
    tx: Sender<Command>,
    status: impl Fn() -> Status + 'static,
    devices: fn() -> Result<Vec<String>, String>,
    opts: ViewOptions,
) -> Div {
    let s = Sigs::new(opts.viz);
    let send: Send = Rc::new(move |c| {
        let _ = tx.send(c);
    });
    if opts.viz {
        send(Command::SetVisualizer(true));
    }
    poll(Rc::new(status), s, Rc::new(opts.startup_error), 0);
    page()
        .flex()
        .flex_col()
        .gap(8.0)
        .p(10.0)
        .child(
            div()
                .flex()
                .flex_row()
                .gap(8.0)
                .child(now_card(s))
                .child(controls_card(s, &send, opts.volume)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(8.0)
                .items_start()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(8.0)
                        .w(330.0)
                        .flex_none()
                        .child(next_card(s))
                        .child(dj_card(s, &send)),
                )
                .child(viz_card(s, &send)),
        )
        .child(settings_card(s, &send, devices, opts.device))
        .child(footer(s))
}

fn now_card(s: Sigs) -> View {
    section("再生中")
        .flex_1()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(line(move || s.cur.title.get(), 20.0).font_weight(FontWeight::SEMIBOLD))
                .child(genre_badge(s.cur.genre)),
        )
        .child(line(
            move || format!("{} · {}", s.cur.meta.get(), s.cur.place.get()),
            13.0,
        ))
        .child(hbar(move || s.cur.pos.get(), rgb(0x1f6feb), 6.0))
        .child(muted(move || s.cur.time.get()))
        .into_view()
}

fn controls_card(s: Sigs, send: &Send, volume: f32) -> View {
    let volume = signal(volume);
    let (send1, send2, send3, send4) = (send.clone(), send.clone(), send.clone(), send.clone());
    let pause = primary_button(move || {
        if s.paused.get() {
            "再生"
        } else {
            "一時停止"
        }
    })
    .w(92.0)
    .on_click(move |_| {
        let p = !s.paused.get_untracked();
        s.paused.set(p);
        send1(Command::SetPaused(p));
    });
    let skip = button("スキップ").on_click(move |_| send2(Command::Skip));
    let vol = slider(
        Binding::new(
            move || volume.get(),
            move |v| {
                volume.set(v);
                send3(Command::SetVolume(v));
            },
        ),
        0.0,
        1.0,
    )
    .flex_1();
    let open = button("譜面を開く…").on_click(move |_| {
        // UI スレッドで同期ダイアログ (開いている間も再生は別スレッドで続く)
        let picked = rfd::FileDialog::new()
            .set_title("再生キューに積む譜面")
            .add_filter("譜面 (YAML)", &["yaml", "yml"])
            .pick_files();
        for p in picked.into_iter().flatten() {
            send4(Command::Enqueue(p));
        }
    });
    section("操作")
        .w(260.0)
        .flex_none()
        .child(div().flex().flex_row().gap(8.0).child(pause).child(skip))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(line("音量", 12.0))
                .child(vol)
                .child(line(move || format!("{:.0}%", volume.get() * 100.0), 12.0).w(36.0)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(open)
                .child(muted(move || format!("キュー {} 曲", s.queued.get()))),
        )
        .into_view()
}

fn next_card(s: Sigs) -> View {
    section("次の曲")
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(line(move || s.next.title.get(), 15.0).font_weight(FontWeight::SEMIBOLD))
                .child(genre_badge(s.next.genre)),
        )
        .child(muted(move || s.next.meta.get()))
        .child(muted(move || s.render.with(|r| r.0.clone())))
        .child(hbar(move || s.render.with(|r| r.1), rgb(0x8957e5), 4.0))
        .into_view()
}

fn dj_card(s: Sigs, send: &Send) -> View {
    let send = send.clone();
    let transition = signal(None::<TransitionKind>);
    let mut kinds = vec![(None, "自動".to_string())];
    kinds.extend(TransitionKind::ALL.map(|k| (Some(k), kind_label(k).to_string())));
    let pick = select(
        Binding::new(
            move || transition.get(),
            move |k| {
                transition.set(k);
                send(Command::SetTransition(k));
            },
        ),
        kinds,
    )
    .w(180.0);
    section("DJ (つなぎ)")
        .child(line(move || s.transition.with(|t| t.0.clone()), 13.0))
        .child(hbar(move || s.transition.with(|t| t.1), rgb(0xd29922), 4.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(line("次のつなぎ", 12.0))
                .child(pick),
        )
        .into_view()
}

fn viz_card(s: Sigs, send: &Send) -> View {
    let send = send.clone();
    let toggle = switch(Binding::new(
        move || s.viz.get(),
        move |on| {
            s.viz.set(on);
            send(Command::SetVisualizer(on));
        },
    ));
    section("可視化")
        .flex_1()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(8.0)
                .child(toggle)
                .child(line(
                    move || {
                        if s.viz.get() {
                            "ON (15 Hz)"
                        } else {
                            "OFF (計算も停止)"
                        }
                    },
                    12.0,
                )),
        )
        .child(dyn_view(move || {
            if s.viz.get() {
                viz_panel(s).into_view()
            } else {
                div().into_view()
            }
        }))
        .into_view()
}

fn genre_row(send: &Send) -> View {
    let genres = signal([true; 5]);
    let toggles: Vec<View> = GENRES
        .iter()
        .enumerate()
        .map(|(i, (_, name))| {
            let send = send.clone();
            toggle_button(
                Binding::new(
                    move || genres.with(|g| g[i]),
                    move |on| {
                        let g = genres.update(|g| {
                            g[i] = on;
                            *g
                        });
                        send(Command::SetSupply(supply_options(&g)));
                    },
                ),
                *name,
            )
            .into_view()
        })
        .collect();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(6.0)
        .child(line("ジャンル", 12.0).w(56.0))
        .children(toggles)
        .child(muted(move || {
            if genres.with(|g| g.iter().all(|x| !x)) {
                "全 OFF = 全ジャンル"
            } else {
                ""
            }
        }))
        .into_view()
}

fn device_row(
    s: Sigs,
    send: &Send,
    devices: fn() -> Result<Vec<String>, String>,
    device: Option<String>,
) -> View {
    let send = send.clone();
    let device = signal(device);
    let list = signal(Vec::<String>::new());
    let enumerate = move || match devices() {
        Ok(l) => list.set(l),
        Err(e) => s.error.set(Some(format!("デバイスの列挙: {e}"))),
    };
    enumerate();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(6.0)
        .child(line("出力", 12.0).w(56.0))
        // 選択肢は再列挙のたびに作り直す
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
            .w(300.0)
            .into_view()
        }))
        .child(button("再列挙").on_click(move |_| enumerate()))
        .into_view()
}

fn settings_card(
    s: Sigs,
    send: &Send,
    devices: fn() -> Result<Vec<String>, String>,
    device: Option<String>,
) -> View {
    section("設定")
        .child(genre_row(send))
        .child(device_row(s, send, devices, device))
        .into_view()
}

/// 負荷・エラー
fn footer(s: Sigs) -> View {
    div()
        .flex()
        .flex_col()
        .gap(2.0)
        .px(4.0)
        .child(muted(move || s.load.get()))
        .child(
            line(
                move || {
                    s.error
                        .get()
                        .map_or(String::new(), |e| format!("エラー: {e}"))
                },
                12.0,
            )
            .dyn_style(|st| st.text_color(theme().danger_text)),
        )
        .into_view()
}

// ---------------------------------------------------------------------------
// 起動
// ---------------------------------------------------------------------------

/// `infinity-bgm [gui] [--device 名|null] [--volume 0〜1] [--no-viz] [--quit-after 秒]`
pub fn run(args: &[String]) -> Result<(), String> {
    let mut cfg = Config::default();
    let (mut viz, mut quit_after) = (true, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} の値がありません"));
        match a.as_str() {
            "--device" => cfg.device = Some(val()?),
            "--volume" => cfg.volume = val()?.parse().map_err(|e| format!("--volume: {e}"))?,
            "--no-viz" => viz = false,
            "--quit-after" => {
                quit_after = Some(
                    val()?
                        .parse::<f64>()
                        .map_err(|e| format!("--quit-after: {e}"))?,
                )
            }
            _ => return Err(format!("不明な引数 '{a}'")),
        }
    }
    // 出力デバイスを開けなくても GUI は開く (音を出さずに動かし、画面でデバイスを選び直せる)
    let (engine, startup_error) = match Engine::start(cfg.clone(), supplier()) {
        Ok(e) => (e, None),
        Err(e) => {
            let null = Config {
                device: Some(NULL_DEVICE.into()),
                ..cfg.clone()
            };
            let msg = format!("{e}。音を出さずに動かしています (出力を選び直してください)");
            (Engine::start(null, supplier())?, Some(msg))
        }
    };
    let tx = engine.sender();
    let engine = Rc::new(engine);
    let e = engine.clone();
    let opts = ViewOptions {
        viz,
        volume: cfg.volume,
        device: cfg.device.clone(),
        startup_error,
    };
    let result = App::new()
        .title("infinity-bgm")
        .size(880, 600)
        .run(move || {
            set_theme(Theme::dark());
            if let Some(secs) = quit_after {
                set_timeout(Duration::from_secs_f64(secs), close_window);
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
                genre: Genre::Trance,
                bpm: 138.0,
                key: "A minor".into(),
                length: 60.0,
                position: 83.0 / 2.0,
                section: Some("drop A".into()),
                bar: 13,
            }),
            device: "テスト出力".into(),
            sample_rate: 48_000,
            ..Status::default()
        }
    }

    fn fake_devices() -> Result<Vec<String>, String> {
        Ok(vec!["* 内蔵スピーカー".into(), "  USB DAC".into()])
    }

    fn start(viz: bool) -> (Ui, mpsc::Receiver<Command>) {
        let (tx, rx) = mpsc::channel();
        let mut ui = Ui::new(move || {
            set_theme(Theme::dark());
            view(
                tx,
                fake_status,
                fake_devices,
                ViewOptions {
                    viz,
                    volume: 0.5,
                    device: None,
                    startup_error: None,
                },
            )
        });
        ui.handle_event(WindowEvent::Resized {
            size: SizeI::new(880, 600),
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

    fn sent(rx: &mpsc::Receiver<Command>) -> Vec<Command> {
        rx.try_iter().collect()
    }

    #[test]
    fn buttons_send_commands() {
        let (mut ui, rx) = start(true);
        assert_eq!(sent(&rx), vec![Command::SetVisualizer(true)]);
        // 状態が画面に出ている
        assert!(has_text("Neon Highway"));
        assert!(has_text("Trance"));
        assert!(has_text("138 BPM · A minor · drop A · 13 小節目"));
        assert!(has_text("0:41 / 1:00"));

        click(&mut ui, "一時停止");
        assert_eq!(sent(&rx), vec![Command::SetPaused(true)]);
        assert!(has_text("再生"));
        click(&mut ui, "再生");
        assert_eq!(sent(&rx), vec![Command::SetPaused(false)]);

        click(&mut ui, "スキップ");
        assert_eq!(sent(&rx), vec![Command::Skip]);

        click(&mut ui, "House");
        let without_house = SupplyOptions {
            genres: vec![Genre::Trance, Genre::Edm, Genre::Eurobeat, Genre::Chiptune],
        };
        assert_eq!(sent(&rx), vec![Command::SetSupply(without_house)]);

        // 再列挙はコマンドを送らない。選択肢は列挙結果から
        click(&mut ui, "再列挙");
        assert!(sent(&rx).is_empty());
        assert!(has_text("OS の既定 (内蔵スピーカー)"));
    }

    #[test]
    fn viz_off_sends_nothing_at_start() {
        let (_ui, rx) = start(false);
        assert!(sent(&rx).is_empty());
        assert!(has_text("OFF (計算も停止)"));
    }

    #[test]
    fn all_genres_off_means_all() {
        assert!(supply_options(&[false; 5]).genres.is_empty());
        assert_eq!(supply_options(&[true; 5]).genres.len(), 5);
        assert_eq!(
            supply_options(&[false, false, false, true, false]).genres,
            vec![Genre::Eurobeat]
        );
    }

    #[test]
    fn supplier_follows_genres() {
        let mut sup = supplier();
        let house = SupplyOptions {
            genres: vec![Genre::House],
        };
        for _ in 0..3 {
            assert_eq!(sup(&house).unwrap().genre, Genre::House);
        }
        // 全ジャンルなら巡回する
        let all = SupplyOptions::default();
        let a = sup(&all).unwrap().title;
        let b = sup(&all).unwrap().title;
        assert_ne!(a, b);
        // 合う譜面が無ければジャンルを無視
        let chip = SupplyOptions {
            genres: vec![Genre::Chiptune],
        };
        assert!(sup(&chip).is_ok());
    }

    #[test]
    fn texts() {
        let t = TransitionInfo {
            kind: TransitionKind::EchoOut,
            active: false,
            waiting: false,
            progress: 0.0,
            starts_in: 12.4,
        };
        assert_eq!(
            transition_text(Some(&t), 0).0,
            "次は エコーアウト · 開始まで 12 秒"
        );
        let a = TransitionInfo {
            active: true,
            progress: 0.426,
            ..t
        };
        assert_eq!(
            transition_text(Some(&a), 0),
            ("エコーアウト 進行中 43%".into(), 0.43)
        );
        assert_eq!(transition_text(None, 3).0, "予定なし (完了 3 回)");
        assert_eq!(mmss(125.9), "2:05");
        assert_eq!(meter_unit(1.0), 1.0);
        assert_eq!(meter_unit(0.0), 0.0);
        assert_eq!(meter_unit(0.001), 0.0); // -60 dB
        let d = device_options(&fake_devices().unwrap());
        assert_eq!(d[0], (None, "OS の既定 (内蔵スピーカー)".into()));
        assert_eq!(d[2], (Some("USB DAC".into()), "USB DAC".into()));
    }
}
