//! Web 版 (docs/web_player.md の 16 章): 作曲 → 描画 → DJ のミキサーを、ブラウザの Worker 1 つから素の export で回す。
//!
//! 流れはネイティブの再生エンジン (`ibgm_player::engine`) のワーカーと同じ: `Dj` が次の曲を欲しがったら
//! ([`Dj::needs_next`]) 繋ぎの区分を決め ([`Dj::next_link`])、前の曲に合わせて作曲し、少しずつ描いて ([`Renderer::render_block`])、
//! 描き終えたら `Dj` に積む。違いは、スレッドの代わりに JS が `work` (描画の 1 区切り) と `mix` (出力の 1 塊) を交互に呼ぶこと。
//!
//! 文字列の受け渡し: JS → wasm は `inbuf` で場所を取って UTF-8 を書く。wasm → JS は位置を返し、長さは `out_len`。
//! wasm のメモリが伸びると JS の view は無効になるので、JS は呼ぶたびに作り直す。
#![cfg(target_arch = "wasm32")]

use ibgm_compose::{After, Endless, GenreId, genre_label, genres_by_group, parse_genre};
use ibgm_core::render::{Renderer, SAMPLE_RATE};
use ibgm_player::dj::{Dj, Song};
use std::cell::RefCell;
use std::fmt::Write;
use std::sync::Arc;

/// 描きかけの次の曲
struct Job {
    r: Renderer,
    pcm: Vec<f32>,
    pos: usize,
    title: String,
    genre: GenreId,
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
    /// 作曲・描画のエラー (status で 1 回だけ渡す)
    error: Option<String>,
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
            error: None,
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

/// ジャンルの一覧 (JSON: `[{"group": 系統の表示名, "genres": [{"id", "label"}]}]`。系統の順)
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
            let score = a.compose.next(&a.genres, after.as_ref(), a.mood);
            match Renderer::new(&score) {
                Ok(r) => {
                    let n = r.total_frames() as usize * 2;
                    a.job = Some(Job {
                        r,
                        pcm: vec![0.0; n],
                        pos: 0,
                        title: score.title.clone(),
                        genre: score.genre,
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
            a.error = Some(format!("{}: NaN・無限大 {} (0 にした)", j.title, j.r.nonfinite()));
        }
        a.after = Some(j.after);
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

/// 再生中の曲の波形のピーク ([`ibgm_player::dj::Waveform::peaks`]。[全体, 低域] の組を `wave_len` 組)
#[unsafe(no_mangle)]
pub extern "C" fn wave() -> *const f32 {
    with(|a| {
        a.dj.now_playing()
            .map_or(std::ptr::null(), |(s, _)| s.wave.peaks.as_ptr().cast())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wave_len() -> usize {
    with(|a| a.dj.now_playing().map_or(0, |(s, _)| s.wave.peaks.len()))
}

/// 状態 (JSON)。`song` は再生中の曲 (繋ぎの最中は前の曲) で、無ければ null。
/// `id` は曲ごとに変わる値 (波形を取り直す合図)、`pos`・`total`・`limit`・`sections` は曲のフレーム、
/// `limit` はシークできる上限 (繋ぎの最中・スキップの予定があれば -1)
#[unsafe(no_mangle)]
pub extern "C" fn status() -> *const u8 {
    with(|a| {
        let mut o = std::mem::take(&mut a.out);
        o.clear();
        o.push_str("{\"song\":");
        match a.dj.now_playing() {
            None => o.push_str("null"),
            Some((s, pos)) => {
                let m = &s.meta;
                let f = pos.max(0.0) as u64;
                let key = m.key_at(f);
                let speed = a.dj.speeds()[0];
                let busy = a.dj.transition_info().is_some_and(|t| t.active || t.skip)
                    || a.dj.skip_waiting();
                let _ = write!(
                    o,
                    "{{\"id\":{},\"pos\":{pos},\"total\":{},\"speed\":{speed},\"bpm\":{},\"limit\":{},\"title\":",
                    Arc::as_ptr(s) as usize,
                    m.total_frames,
                    m.bpm_at(f) * speed,
                    if busy { -1.0 } else { a.dj.scrub_limit() },
                );
                js(&mut o, &s.title);
                o.push_str(",\"genre\":");
                js(&mut o, genre_label(s.genre));
                o.push_str(",\"key\":");
                js(&mut o, &format!("{} {}", key.root, format!("{:?}", key.scale).to_lowercase()));
                o.push_str(",\"section\":");
                let sec = m.sections.iter().find(|x| x.start <= f && f < x.end);
                js(
                    &mut o,
                    &sec.map_or(String::new(), |x| match (&x.label, &x.name) {
                        (l, _) if !l.is_empty() => l.clone(),
                        (_, n) if !n.is_empty() => n.clone(),
                        _ => format!("{:?}", x.kind).to_lowercase(),
                    }),
                );
                o.push_str(",\"mood\":");
                match m.mood {
                    Some(md) => drop(write!(o, "{}", md.brightness)),
                    None => o.push_str("null"),
                }
                o.push_str(",\"sections\":[");
                for (i, x) in m.sections.iter().enumerate() {
                    let _ = write!(o, "{}{}", if i > 0 { "," } else { "" }, x.start);
                }
                o.push_str("]}");
            }
        }
        o.push_str(",\"next\":");
        match (&a.job, a.dj.upcoming()) {
            (Some(j), _) => {
                o.push_str("{\"title\":");
                js(&mut o, &j.title);
                let _ = write!(o, ",\"progress\":{}}}", j.r.progress());
            }
            (None, Some((s, _))) => {
                o.push_str("{\"title\":");
                js(&mut o, &s.title);
                o.push_str(",\"progress\":1}");
            }
            (None, None) => o.push_str("null"),
        }
        let _ = write!(
            o,
            ",\"transition\":{},\"error\":",
            a.dj.transition_info().is_some_and(|t| t.active),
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
