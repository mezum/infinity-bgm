//! Web 版 (docs/web_player.md の 16 章): 作曲 → 描画 → DJ のミキサーを、ブラウザの Worker 1 つから素の export で回す。
//!
//! 流れはネイティブの再生エンジン (`ibgm_player::engine`) のワーカーと同じ: `Dj` が次の曲を欲しがったら
//! ([`Dj::needs_next`]) 繋ぎの区分を決め ([`Dj::next_link`])、前の曲に合わせて作曲し、少しずつ描いて ([`Renderer::render_block`])、
//! 描き終えたら `Dj` に積む。違いは、スレッドの代わりに JS が `work` (描画の 1 区切り) と `mix` (出力の 1 塊) を交互に呼ぶこと。
//!
//! 文字列の受け渡し: JS → wasm は `inbuf` で場所を取って UTF-8 を書く。wasm → JS は位置を返し、長さは `out_len`。
//! wasm のメモリが伸びると JS の view は無効になるので、JS は呼ぶたびに作り直す。
#![cfg(target_arch = "wasm32")]

use ibgm_compose::{
    After, Endless, GenreId, Options, find_genre, generate, genre_label, genres_by_group,
    parse_genre,
};
use ibgm_core::render::{RenderMeta, Renderer, SAMPLE_RATE};
use ibgm_player::dj::{DeckView, Dj, Song, TransitionInfo, TransitionKind};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt::Write;
use std::sync::Arc;

const SR: f64 = SAMPLE_RATE as f64;
/// 波形の表示用に残すミキサーの塊の記録の数 (先行して送る量より長く)
const HIST_LEN: usize = 256;

/// 描きかけの次の曲
struct Job {
    r: Renderer,
    pcm: Vec<f32>,
    pos: usize,
    title: String,
    genre: GenreId,
    seed: u64,
    after: After,
}

struct App {
    compose: Endless,
    dj: Dj,
    genres: Vec<GenreId>,
    mood: Option<i8>,
    /// 直前に描き終えた曲の終わり (次の曲をこれに合わせる)
    after: Option<After>,
    job: Option<Job>,
    mix: Vec<f32>,
    input: Vec<u8>,
    out: String,
    hist: VecDeque<(u64, [Option<DeckView>; 2])>,
    /// 最後に [`status`] で出したデッキ (波形を渡す元)
    shown: [Option<DeckView>; 2],
    /// 作曲・描画のエラー (status で 1 回だけ渡す)
    error: Option<String>,
    /// [`restore`] で決めた最初の曲 (ジャンル, シード)
    first: Option<(GenreId, u64)>,
    /// 描き終えた最近の曲の (曲名, シード)。status で再生中の曲のシードを引く
    seeds: VecDeque<(String, u64)>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static PANIC: RefCell<String> = const { RefCell::new(String::new()) };
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with_borrow_mut(|a| f(a.as_mut().expect("init の前")))
}

/// 文字列を JSON の文字列にして足す
fn js(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// 初期化。`seed` は作曲と繋ぎの選び方の乱数の種 (JS が `crypto.getRandomValues` で決める)
#[unsafe(no_mangle)]
pub extern "C" fn init(seed_hi: u32, seed_lo: u32) {
    // パニックしたら (wasm は unreachable で止まる) 理由を JS が `panic_msg` で読めるように残す
    std::panic::set_hook(Box::new(|p| PANIC.with_borrow_mut(|s| *s = p.to_string())));
    let seed = (seed_hi as u64) << 32 | seed_lo as u64;
    APP.with_borrow_mut(|a| {
        *a = Some(App {
            compose: Endless::new(seed),
            dj: Dj::new(seed),
            genres: vec![],
            mood: None,
            after: None,
            job: None,
            mix: vec![],
            input: vec![],
            out: String::new(),
            hist: VecDeque::new(),
            shown: [None, None],
            error: None,
            first: None,
            seeds: VecDeque::new(),
        })
    });
}

/// JS が文字列を書く場所 (`len` バイト)
#[unsafe(no_mangle)]
pub extern "C" fn inbuf(len: usize) -> *mut u8 {
    with(|a| {
        a.input.resize(len, 0);
        a.input.as_mut_ptr()
    })
}

/// 直前に返した文字列の長さ (バイト)
#[unsafe(no_mangle)]
pub extern "C" fn out_len() -> usize {
    with(|a| a.out.len())
}

/// パニックの理由 (UTF-8 の位置。長さは `panic_len`)
#[unsafe(no_mangle)]
pub extern "C" fn panic_msg() -> *const u8 {
    PANIC.with_borrow(|s| s.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn panic_len() -> usize {
    PANIC.with_borrow(|s| s.len())
}

/// ジャンルの一覧 (JSON: `[{"group": 系統の表示名, "genres": [{"id", "label", "blurb"}]}]`。系統の順。
/// `blurb` はタグを押すと出す特徴の説明 (`GenreDef::blurb`。デスクトップ版と同じ文。無ければ空)
#[unsafe(no_mangle)]
pub extern "C" fn genres() -> *const u8 {
    with(|a| {
        let o = &mut a.out;
        o.clear();
        o.push('[');
        for (i, (g, defs)) in genres_by_group().into_iter().enumerate() {
            o.push_str(if i > 0 { ",{\"group\":" } else { "{\"group\":" });
            js(o, g.label());
            o.push_str(",\"genres\":[");
            for (j, d) in defs.iter().enumerate() {
                o.push_str(if j > 0 { ",{\"id\":" } else { "{\"id\":" });
                js(o, d.id.as_str());
                o.push_str(",\"label\":");
                js(o, d.label);
                o.push_str(",\"blurb\":");
                js(o, d.blurb);
                o.push('}');
            }
            o.push_str("]}");
        }
        o.push(']');
        o.as_ptr()
    })
}

/// 作曲の設定: `inbuf` に書いたジャンルの名前 (カンマ区切り。空 = 全部)、明るさ (-2〜2。範囲の外 = おまかせ)。
/// 次に作曲する曲から効く (ネイティブの `Command::SetSupply` と同じ)
#[unsafe(no_mangle)]
pub extern "C" fn set_options(len: usize, mood: i32) {
    with(|a| {
        let names = std::str::from_utf8(&a.input[..len]).unwrap_or("");
        a.genres = names
            .split(',')
            .filter_map(|n| parse_genre(n.trim()).ok().map(|d| d.id))
            .collect();
        a.mood = (-2..=2).contains(&mood).then_some(mood as i8);
    });
}

/// つなぎ方の選択肢 (JSON: `[{"name", "label"}]`。[`TransitionKind::registered`] の順。デスクトップ版の「つなぎ方」と同じ。先頭の「自動」は含まない)
#[unsafe(no_mangle)]
pub extern "C" fn transitions() -> *const u8 {
    with(|a| {
        let o = &mut a.out;
        o.clear();
        o.push('[');
        for (i, k) in TransitionKind::registered().enumerate() {
            o.push_str(if i > 0 { ",{\"name\":" } else { "{\"name\":" });
            js(o, k.name());
            o.push_str(",\"label\":");
            js(o, k.label());
            o.push('}');
        }
        o.push(']');
        o.as_ptr()
    })
}

/// 次回以降のつなぎ方を `inbuf` に書いた名前 (`len` バイト) に固定する。空・知らない名前 = 自動
/// ([`Dj::set_transition`]。ネイティブの `Command::SetTransition` と同じ)
#[unsafe(no_mangle)]
pub extern "C" fn set_transition(len: usize) {
    with(|a| {
        let k = std::str::from_utf8(&a.input[..len])
            .ok()
            .and_then(TransitionKind::parse);
        a.dj.set_transition(k);
    });
}

/// 次の曲を捨てて作り直す (描きかけなら中断して捨てる)。つなぎの最中・曲が無いときは何もしない
/// ([`Dj::drop_next`]。ネイティブの `Command::Regenerate` と同じ。次の曲は [`work`] がいつもの選び方で作る)。捨てたら 1
#[unsafe(no_mangle)]
pub extern "C" fn regenerate() -> u32 {
    with(|a| {
        let dropped = a.dj.drop_next();
        if dropped {
            a.job = None;
        }
        dropped as u32
    })
}

/// 最初の曲を、`inbuf` に書いたジャンル (`len` バイト) とシードで作る (明るさは [`set_options`] の値)。
/// 画面には出さない口で、開発用サーバの再読み込みのあとに前の曲を作り直すのに使う (status の `a.id`・`a.seed`)。
/// 同じジャンル・シード・明るさからは同じ曲になる。最初の曲を作る前に呼ぶ
#[unsafe(no_mangle)]
pub extern "C" fn restore(len: usize, seed_hi: u32, seed_lo: u32) {
    with(|a| {
        let name = std::str::from_utf8(&a.input[..len]).unwrap_or("");
        if let Ok(d) = parse_genre(name.trim()) {
            a.first = Some((d.id, (seed_hi as u64) << 32 | seed_lo as u64));
        }
    });
}

/// 作曲・描画の 1 区切り: 描きかけの曲があれば最大 `frames` フレーム描き、描き終えたら `Dj` に積む。
/// 無ければ、`Dj` が次の曲を欲しがっているときだけ作曲して描き始める。
/// 戻り値: 0 = することが無い、1 = 描き進めた (まだ続きがある)、2 = 1 曲を描き終えて積んだ、3 = 作曲した (描くのは次の呼び出しから)
#[unsafe(no_mangle)]
pub extern "C" fn work(frames: usize) -> u32 {
    with(|a| {
        let Some(j) = &mut a.job else {
            if !a.dj.needs_next() {
                return 0;
            }
            let link = a.dj.next_link();
            let after = a.after.clone().map(|p| After { link, ..p });
            let score = match a
                .first
                .take()
                .and_then(|(g, seed)| Some((find_genre(g.as_str())?, seed)))
            {
                Some((g, seed)) => {
                    let s = generate(
                        g,
                        seed,
                        &Options {
                            mood: a.mood,
                            ..Options::default()
                        },
                    );
                    a.compose.note(&s);
                    s
                }
                None => a.compose.next(&a.genres, after.as_ref(), a.mood),
            };
            match Renderer::new(&score) {
                Ok(r) => {
                    let n = r.total_frames() as usize * 2;
                    a.job = Some(Job {
                        r,
                        pcm: vec![0.0; n],
                        pos: 0,
                        title: score.title.clone(),
                        genre: score.genre,
                        seed: score.seed,
                        after: After::of(&score),
                    })
                }
                // 作れなかった譜面は捨て、次の呼び出しで別の曲を作る
                Err(e) => a.error = Some(format!("{}: {e}", score.title)),
            }
            return 3;
        };
        let end = (j.pos + frames * 2).min(j.pcm.len());
        j.pos += j.r.render_block(&mut j.pcm[j.pos..end]) * 2;
        if !j.r.is_done() {
            return 1;
        }
        let j = a.job.take().unwrap();
        if j.r.nonfinite() > 0 {
            a.error = Some(format!(
                "{}: NaN・無限大 {} (0 にした)",
                j.title,
                j.r.nonfinite()
            ));
        }
        a.after = Some(j.after);
        a.seeds.push_back((j.title.clone(), j.seed));
        if a.seeds.len() > 4 {
            a.seeds.pop_front();
        }
        let song = Song::new(j.title, j.genre, j.r.meta().clone(), j.pcm);
        a.dj.push(Arc::new(song));
        2
    })
}

/// 描きかけの曲の進み (0〜1。無ければ 1)
#[unsafe(no_mangle)]
pub extern "C" fn progress() -> f32 {
    with(|a| a.job.as_ref().map_or(1.0, |j| j.r.progress()))
}

/// 次の曲が要るまでの秒数 ([`Dj::secs_until_needed`]。描画の速さの調整に使う。無限大は大きな数に)
#[unsafe(no_mangle)]
pub extern "C" fn need_in() -> f64 {
    with(|a| a.dj.secs_until_needed().min(1e9))
}

/// ミキサーで `frames` フレーム (48 kHz、インターリーブのステレオ f32) を作り、その位置を返す。曲が無い間は無音
#[unsafe(no_mangle)]
pub extern "C" fn mix(frames: usize) -> *const f32 {
    with(|a| {
        a.mix.resize(frames * 2, 0.0);
        // 波形の表示用: 塊ごとの (出力フレーム, デッキの状態)。聞こえている位置を引くため (ネイティブの再生エンジンと同じ)
        a.hist.push_back((a.dj.frames_out(), a.dj.view()));
        if a.hist.len() > HIST_LEN {
            a.hist.pop_front();
        }
        a.dj.process(&mut a.mix);
        a.mix.as_ptr()
    })
}

/// 今すぐ (次の小節頭から) 次の曲へ繋ぐ ([`Dj::skip`])
#[unsafe(no_mangle)]
pub extern "C" fn skip() {
    with(|a| a.dj.skip());
}

/// 再生中の曲の `frame` へ飛ぶ ([`Dj::seek_to`]。曲頭〜次の繋ぎの少し手前に収める。繋ぎの最中・スキップの予定があれば無視)。
/// `back` は出力側に先行して送ってまだ聞こえていないフレーム数。1 を返したら、JS は送ってある分を捨てる
#[unsafe(no_mangle)]
pub extern "C" fn seek(frame: f64, back: f64) -> u32 {
    with(|a| a.dj.seek_to(frame, back) as u32)
}

/// 波形の表示に使ったデッキ i ([`status`] の `decks[i]`) の曲の波形のピーク ([`Waveform::peaks`]。[全体, 低域] の組を `wave_len` 組)
#[unsafe(no_mangle)]
pub extern "C" fn wave(i: usize) -> *const f32 {
    with(|a| {
        a.shown[i]
            .as_ref()
            .map_or(std::ptr::null(), |d| d.wave.peaks.as_ptr().cast())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wave_len(i: usize) -> usize {
    with(|a| a.shown[i].as_ref().map_or(0, |d| d.wave.peaks.len()))
}

/// デッキ i の曲の目盛り (JSON: `{"total", "beats", "bars", "sections"}`。曲のフレーム)
#[unsafe(no_mangle)]
pub extern "C" fn wave_marks(i: usize) -> *const u8 {
    with(|a| {
        let mut o = std::mem::take(&mut a.out);
        o.clear();
        if let Some(d) = &a.shown[i] {
            let w = &d.wave;
            let _ = write!(o, "{{\"total\":{}", w.total_frames);
            for (k, v) in [
                ("beats", &w.beats),
                ("bars", &w.bars),
                ("sections", &w.sections),
            ] {
                let _ = write!(o, ",\"{k}\":[");
                for (n, f) in v.iter().enumerate() {
                    let _ = write!(o, "{}{f}", if n > 0 { "," } else { "" });
                }
                o.push(']');
            }
            o.push('}');
        } else {
            o.push_str("null");
        }
        a.out = o;
        a.out.as_ptr()
    })
}

fn mmss(t: f64) -> String {
    let t = t.max(0.0) as u64;
    format!("{}:{:02}", t / 60, t % 60)
}

/// `a` と `b` を `sep` でつなぐ (片方が空なら他方)
fn join(a: String, sep: &str, b: String) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b,
        (_, true) => a,
        _ => a + sep + &b,
    }
}

/// 曲の表示 (ネイティブの GUI の `TrackView`): (テンポ, キー・明るさ, セクション, 経過/全長・小節)
fn track(m: &RenderMeta, frame: f64, speed: f64) -> [String; 4] {
    let f = frame.max(0.0) as u64;
    let key = m.key_at(f);
    let key = format!("{} {}", key.root, format!("{:?}", key.scale).to_lowercase());
    let bpm = m.bpm_at(f) * speed;
    [
        match speed {
            v if (v - 1.0).abs() < 0.0005 => format!("{bpm:.0} bpm"),
            v => format!("{bpm:.1} bpm ({:+.2}%)", (v - 1.0) * 100.0),
        },
        match m.mood {
            Some(md) => format!("{key} · 明るさ {:+.1}", md.brightness),
            None => key,
        },
        m.sections
            .iter()
            .find(|s| s.start <= f && f < s.end)
            .map_or("-".into(), |s| match (&s.label, &s.name) {
                (l, _) if !l.is_empty() => l.clone(),
                (_, n) if !n.is_empty() => n.clone(),
                _ => format!("{:?}", s.kind).to_lowercase(),
            }),
        format!(
            "{}/{}・{} 小節目",
            mmss(f as f64 / SR),
            mmss(m.total_frames as f64 / SR),
            m.bar_at(f)
        ),
    ]
}

fn quant(x: f64, steps: f64) -> f32 {
    ((x.clamp(0.0, 1.0) * steps).round() / steps) as f32
}

/// つなぎの表示 (ネイティブの GUI の `transition_text` と同じ文)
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

/// 「次の曲」のカードの下端の行とゲージ (ネイティブの GUI の `next_foot` と同じ): (文, 進み 0〜1, つなぎか)
fn next_foot(a: &App) -> (String, f32, bool) {
    let t = a.dj.transition_info();
    let t = t.as_ref();
    let skip_waiting = a.dj.skip_waiting();
    if let Some(t) = t.filter(|t| t.active && !t.waiting) {
        let (text, p) = transition_text(Some(t), a.dj.completed(), false);
        return (format!("つなぎ: {text}"), p, true);
    }
    if let Some(j) = &a.job {
        let wait = if skip_waiting {
            " · 届き次第スキップ"
        } else if t.is_some_and(|t| t.waiting) {
            " · ループで延長中"
        } else {
            ""
        };
        let p = j.r.progress() as f64;
        return (
            format!("レンダリング中 {:.0}%{wait}", p * 100.0),
            quant(p, 100.0),
            false,
        );
    }
    match (t, a.dj.upcoming()) {
        (Some(_), _) => {
            let (text, _) = transition_text(t, a.dj.completed(), skip_waiting);
            (format!("つなぎ: {text}"), 0.0, true)
        }
        (None, Some(_)) => ("準備完了".into(), 0.0, false),
        (None, None) => ("作曲中".into(), 0.0, false),
    }
}

/// 出力フレーム `at` (いま聞こえている位置) のデッキの状態 (ネイティブの再生エンジンの `heard` と同じ)。それより古い記録は捨てる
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

/// 状態 (JSON)。`back` は出力側に先行して送ってまだ聞こえていないフレーム数 (表示はその分だけ戻した、聞こえている位置)。
/// - `a`: 再生中の曲 (繋ぎの最中は前の曲。無ければ null)。`id`・`seed` は作り直すためのジャンルの名前とシード ([`restore`])。`line` は経過・小節・テンポ・キー・明るさの行、`place` はセクション、
///   `limit` はシークできる上限 (曲のフレーム。繋ぎの最中・スキップの予定があれば -1)、`total` は曲の長さ
/// - `b`: 次の曲 (描画中を含む。無ければ null)。`foot`: 次の曲のカードの下端 (`text`・`p`・`tr` = つなぎか)
/// - `regen`: 作り直せるか (曲があり、つなぎの最中でない。デスクトップ版の作り直すボタンと同じ条件)
/// - `done`: 終わったつなぎの数 (増えたら曲の切れ目)
/// - `decks`: 波形の 2 デッキ (`id` は波形ごとに変わる値、`frame`・`speed`・`jumpy`・`cues` は `DeckView`)
#[unsafe(no_mangle)]
pub extern "C" fn status(back: f64) -> *const u8 {
    with(|a| {
        let at = a.dj.frames_out() as f64 - back;
        if let Some(d) = heard(&mut a.hist, at) {
            a.shown = d;
        }
        let mut o = std::mem::take(&mut a.out);
        o.clear();
        o.push_str("{\"a\":");
        match a.dj.now_playing() {
            None => o.push_str("null"),
            Some((s, pos)) => {
                // 聞こえている位置 (デッキ A が同じ曲なら、その位置)
                let pos = match &a.shown[0] {
                    Some(d) if Arc::ptr_eq(&d.wave, &s.wave) => d.frame,
                    _ => pos - back * a.dj.speeds()[0],
                };
                let [tempo, meta, place, time] = track(&s.meta, pos, a.dj.speeds()[0]);
                let busy = a.dj.transition_info().is_some_and(|t| t.active || t.skip)
                    || a.dj.skip_waiting();
                o.push_str("{\"title\":");
                js(&mut o, &s.title);
                o.push_str(",\"genre\":");
                js(&mut o, genre_label(s.genre));
                o.push_str(",\"id\":");
                js(&mut o, s.genre.as_str());
                if let Some((_, seed)) = a.seeds.iter().find(|x| x.0 == s.title) {
                    let _ = write!(o, ",\"seed\":{seed}");
                }
                o.push_str(",\"line\":");
                js(
                    &mut o,
                    &join(join(time, "・", tempo), "・", meta.replace(" · ", "・")),
                );
                o.push_str(",\"place\":");
                js(&mut o, &place);
                let _ = write!(
                    o,
                    ",\"limit\":{},\"total\":{}}}",
                    if busy { -1.0 } else { a.dj.scrub_limit() },
                    s.meta.total_frames
                );
            }
        }
        o.push_str(",\"b\":");
        let b = match (&a.job, a.dj.upcoming()) {
            (Some(j), _) => Some((&j.title, j.genre, j.r.meta(), 0.0, 1.0)),
            (None, Some((s, f))) => Some((
                &s.title,
                s.genre,
                &s.meta,
                f.unwrap_or(0.0),
                a.dj.speeds()[1],
            )),
            _ => None,
        };
        match b {
            None => o.push_str("null"),
            Some((title, genre, meta, f, speed)) => {
                let [tempo, key, ..] = track(meta, f, speed);
                o.push_str("{\"title\":");
                js(&mut o, title);
                o.push_str(",\"genre\":");
                js(&mut o, genre_label(genre));
                o.push_str(",\"line\":");
                js(&mut o, &join(tempo, " · ", key));
                o.push('}');
            }
        }
        let (text, p, tr) = next_foot(a);
        o.push_str(",\"foot\":{\"text\":");
        js(&mut o, &text);
        let _ = write!(o, ",\"p\":{p},\"tr\":{tr}}},\"decks\":[");
        for (i, d) in a.shown.iter().enumerate() {
            o.push_str(if i > 0 { "," } else { "" });
            let Some(d) = d else {
                o.push_str("null");
                continue;
            };
            let _ = write!(
                o,
                "{{\"id\":{},\"frame\":{},\"speed\":{},\"jumpy\":{},\"cues\":[",
                Arc::as_ptr(&d.wave) as usize,
                d.frame,
                d.speed,
                d.jumpy
            );
            for (k, (f, label)) in d.cues.iter().enumerate() {
                let _ = write!(o, "{}[{f},\"{label}\"]", if k > 0 { "," } else { "" });
            }
            o.push_str("]}");
        }
        let regen = a.dj.now_playing().is_some()
            && a.dj.transition_info().is_none_or(|t| !t.active);
        let _ = write!(
            o,
            "],\"regen\":{regen},\"done\":{},\"error\":",
            a.dj.completed()
        );
        match a.error.take() {
            Some(e) => js(&mut o, &e),
            None => o.push_str("null"),
        }
        o.push('}');
        a.out = o;
        a.out.as_ptr()
    })
}

/// 出力の標本化周波数 (48 kHz 固定)
#[unsafe(no_mangle)]
pub extern "C" fn sample_rate() -> u32 {
    SAMPLE_RATE
}
