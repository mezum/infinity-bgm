//! 表示の文と計算 (デスクトップ版の画面と Web 版で共通。cpal・画面に依存しない)

use crate::dj::{DeckView, TransitionInfo};
use crate::render::{RenderMeta, SAMPLE_RATE, SectionMark};
use crate::score::GenreId;
use std::collections::VecDeque;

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
    /// 長さと現在位置 (秒)。位置は出力の遅延の見積もり ([`Status::latency`](crate::engine::Status::latency)) を差し引いた、聞こえている位置
    pub length: f64,
    pub position: f64,
    /// 現在のセクション (名前があれば名前、無ければ種類)
    pub section: Option<String>,
    /// 現在の小節 (1 始まり)
    pub bar: u32,
    /// 明るさ (譜面に書いてあれば。作曲時の設定とスコア)
    pub mood: Option<crate::score::MoodInfo>,
}

impl TrackStatus {
    /// 実際のテンポ。伸縮・可変速で本来のテンポから 0.05% 以上ずれていれば倍率も出す
    pub fn tempo(&self) -> String {
        match self.speed {
            v if (v - 1.0).abs() < 0.0005 => format!("{:.0} bpm", self.bpm),
            v => format!("{:.1} bpm ({:+.2}%)", self.bpm, (v - 1.0) * 100.0),
        }
    }

    /// キー・明るさ
    pub fn meta(&self) -> String {
        match self.mood {
            Some(m) => format!("{} · 明るさ {:+.1}", self.key, m.brightness),
            None => self.key.clone(),
        }
    }

    /// 経過/全長・小節
    pub fn time(&self) -> String {
        format!(
            "{}/{}・{} 小節目",
            mmss(self.position),
            mmss(self.length),
            self.bar
        )
    }
}

fn mmss(t: f64) -> String {
    let t = t.max(0.0) as u64;
    format!("{}:{:02}", t / 60, t % 60)
}

/// 画面に出すセクションの名前: ジャンルでの呼び名 → 譜面の名前 → 種類名の順に空でない方
fn section_name(s: &SectionMark) -> String {
    match (&s.label, &s.name) {
        (l, _) if !l.is_empty() => l.clone(),
        (_, n) if !n.is_empty() => n.clone(),
        _ => format!("{:?}", s.kind).to_lowercase(),
    }
}

/// 曲のフレーム `frame` の状態 (`speed` は再生速度の倍率)
pub fn track_status(
    title: &str,
    genre: GenreId,
    m: &RenderMeta,
    frame: f64,
    speed: f64,
) -> TrackStatus {
    let f = frame.max(0.0) as u64;
    let key = m.key_at(f);
    TrackStatus {
        title: title.into(),
        genre,
        bpm: m.bpm_at(f) * speed,
        speed,
        key: format!("{} {}", key.root, format!("{:?}", key.scale).to_lowercase()),
        length: m.total_frames as f64 / SAMPLE_RATE as f64,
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
pub fn heard(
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

/// `a` と `b` を `sep` でつなぐ (片方が空なら他方)
pub fn join(a: String, sep: &str, b: String) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b,
        (_, true) => a,
        _ => a + sep + &b,
    }
}

/// 0〜1 に収め、`steps` 段に丸める
pub fn quant(x: f64, steps: f64) -> f32 {
    ((x.clamp(0.0, 1.0) * steps).round() / steps) as f32
}

/// トランジションの表示 (文, 進捗 0〜1)。`skip_waiting` はスキップを受けて次の曲を待っている
pub fn transition_text(t: Option<&TransitionInfo>, done: u64, skip_waiting: bool) -> (String, f32) {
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
/// `rendering` はレンダリング中の曲の進み、`ready` は次の曲があるか
pub fn next_foot(
    t: Option<&TransitionInfo>,
    done: u64,
    skip_waiting: bool,
    rendering: Option<f32>,
    ready: bool,
) -> (String, f32, bool) {
    if let Some(t) = t.filter(|t| t.active && !t.waiting) {
        let (text, p) = transition_text(Some(t), done, false);
        return (format!("つなぎ: {text}"), p, true);
    }
    if let Some(p) = rendering {
        let wait = if skip_waiting {
            " · 届き次第スキップ"
        } else if t.is_some_and(|t| t.waiting) {
            " · ループで延長中"
        } else {
            ""
        };
        return (
            format!("レンダリング中 {:.0}%{wait}", p * 100.0),
            quant(p as f64, 100.0),
            false,
        );
    }
    match (t, ready) {
        (Some(_), _) => {
            let (text, _) = transition_text(t, done, skip_waiting);
            (format!("つなぎ: {text}"), 0.0, true)
        }
        (None, true) => ("準備完了".into(), 0.0, false),
        (None, false) => ("作曲中".into(), 0.0, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn mmss_rounds_down() {
        assert_eq!(mmss(125.9), "2:05");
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
        assert_eq!(section_name(&s), "drop");
        s.name = "drop A".into();
        assert_eq!(section_name(&s), "drop A");
        s.label = "メイン・ドロップ".into();
        assert_eq!(section_name(&s), "メイン・ドロップ");
    }
}
