//! nudisco 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // ニューディスコは長調が主 (docs/genres.md「ニューディスコ」)。ドリア・短調は 4.5 割
    minor_max: 0.55,
    // キックのキレ: キレの考え方を部品の変種と一緒に当てた (`disco`): 変種 0 は -8.5、-5.8、220
    kick: Some((-7.5, -7.0, 245.0)),
    ..Limits::DEFAULT
};

/// ニューディスコらしい音 (docs/sound_design.md「ニューディスコ」): ドロップ (フェイクドロップを除く) は 4 つ打ち (ブレイクの前の
/// `four_stop` の 4 拍目を除く)、
/// 2・4 拍のクラップ、8 分裏のオープンハットが毎小節で、クラップ・オープンハットは他の位置に無い。16 分のハットと
/// ギターのカッティングにスウィングが掛かる (clip が `_sw`)。鍵盤の刻みとギターはチェーンの頭がローパスで、ヴァースの
/// ある曲はそのカットオフを開くオートメーションがある (フィルタのループ)。リードはボーカルチョップ風の音色。
/// ベース・リード・鍵盤・ギター・駆け上がりの 3.2〜8 kHz に刺さる山が無く、ベース・リードの 4 kHz 以上は全体の -12 dB 以下
#[test]
fn nudisco_sound() {
    use crate::fx::FxSpec;
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for &seed in &SEEDS {
        let s = generate(Genre::NuDisco, seed, &Options::default());
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        // ブレイクの前の最後の小節は 4 拍目のキックを抜く (`four_stop`)
        let stops = s
            .tracks
            .iter()
            .filter(|t| t.name == "kick")
            .flat_map(|t| &t.clips)
            .filter(|c| {
                c.clip == "four_stop"
                    && s.sections
                        .iter()
                        .any(|x| real(x) && (x.at..x.at + x.bars).contains(&c.at.bar))
            })
            .count();
        let (kick, n) = beat_hist_where(&s, "kick", real);
        if [0, 4, 8].iter().any(|b| kick.get(b) != Some(&n)) || kick.get(&12) != Some(&(n - stops))
        {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (clap, n) = beat_hist_where(&s, "clap", real);
        if clap.get(&4) != Some(&n) || clap.get(&12) != Some(&n) || clap.len() != 2 {
            bad.push(format!("{seed}: ドロップのクラップ {clap:?} / {n} 小節"));
        }
        let (ohat, n) = beat_hist_where(&s, "ohat", real);
        if [2, 6, 10, 14].iter().any(|b| ohat.get(b) != Some(&n)) || ohat.len() != 4 {
            bad.push(format!(
                "{seed}: ドロップのオープンハット {ohat:?} / {n} 小節"
            ));
        }
        for t in ["hat", "gtr"] {
            let tr = s.tracks.iter().find(|x| x.name == t).unwrap();
            if !tr.clips.iter().any(|c| c.clip.ends_with("_sw")) {
                bad.push(format!("{seed}: {t} にスウィングが無い"));
            }
        }
        let verse = s.sections.iter().any(|x| x.kind == K::Verse);
        for t in ["chords", "gtr"] {
            let tr = s.tracks.iter().find(|x| x.name == t).unwrap();
            if !matches!(tr.fx.first(), Some(FxSpec::Filter(_))) {
                bad.push(format!("{seed}: {t} のチェーンの頭がローパスでない"));
            }
            let open = tr
                .clips
                .iter()
                .any(|c| c.param.as_deref() == Some("fx.filter.cutoff"));
            if verse && !open {
                bad.push(format!("{seed}: {t} のフィルタのループが無い"));
            }
        }
        match &s.tracks.iter().find(|t| t.name == "lead").unwrap().inst {
            crate::score::Instrument::Synth(p)
                if p.preset == Some(crate::synth::Preset::DiscoVox) => {}
            _ => bad.push(format!("{seed}: リードがボーカルチョップ風でない")),
        }
    }
    let s = generate(Genre::NuDisco, SEEDS[0], &Options::default());
    let (idx, hf) = track_hf(&s, &["bass", "lead", "chords", "gtr", "arp", "hat"]);
    for (&i, h) in idx.iter().zip(&hf) {
        let t = s.tracks[i].name.as_str();
        let r4 = h.ratio_db(4000.0);
        println!("{t}: >4k {r4:.1} / 3.2〜8k の山 {:+.1} dB", h.peak_3k8k());
        // ハットのノイズは元から高域が主なので見るだけ (音程のあるパートを検査する)
        if t != "hat" && (h.peak_3k8k() > 0.0 || (matches!(t, "bass" | "lead") && r4 > -12.0)) {
            bad.push(format!(
                "{t}: 4 kHz 以上 {r4:.1} dB、山 {:+.1} dB",
                h.peak_3k8k()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ニューディスコの形 (20 曲、docs/genres.md「ニューディスコ」): 112〜122 BPM、長調系 (3 度が長い) が 4 割以上、
/// セットアップ 8 小節と 8 小節単位のセクション、曲の長さ 2:00〜5:00、ブレイクか落ちサビが必ずある。ドロップのベースは
/// ニューディスコの型 (オクターブ・シンコペーション・スラップ風・ファンク) で、オクターブを跳ねる型が半分以上。
/// 最後のドロップにリード・鍵盤の刻み・ギター・ストリングス (白玉と駆け上がり) が揃う
#[test]
fn nudisco_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut major, mut oct, mut drops) = (0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::NuDisco, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(112.0..=122.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        major += (s.key[0].scale.semis(2) == 4) as u64;
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if !s
            .sections
            .iter()
            .any(|x| x.kind == SectionKind::Break || x.name.starts_with("quiet drop"))
        {
            bad.push(format!("{seed}: ブレイクも落ちサビも無い"));
        }
        for c in s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| {
                s.sections
                    .iter()
                    .any(|x| x.kind == SectionKind::Drop && x.at == c.at.bar)
            })
        {
            let c = c.clip.trim_end_matches("_f");
            drops += 1;
            oct += matches!(c, "bass_oct" | "bass_disco" | "bass_disco_slap") as u64;
            if ![
                "bass_oct",
                "bass_disco",
                "bass_disco_slap",
                "bass_funk",
                "bass_pump",
            ]
            .contains(&c)
            {
                bad.push(format!("{seed}: ドロップのベース {c}"));
            }
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["lead", "chords", "gtr", "pad", "arp"] {
            let lo = (last.at - 1) as f64 * 4.0;
            let hi = lo + last.bars as f64 * 4.0;
            if !stats::expand(&s, t)
                .iter()
                .any(|e| (lo..hi).contains(&e.beat))
            {
                bad.push(format!("{seed}: 最後のドロップに {t} が無い"));
            }
        }
    }
    println!("長調系 {major} / {n}、オクターブを跳ねるベース {oct} / {drops} (ドロップの頭)");
    if major * 10 < n * 4 || oct * 2 < drops {
        bad.push(format!("長調系 {major}、オクターブ {oct} / {drops}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
