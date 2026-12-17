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
        if !s.sections.iter().any(|x| {
            x.kind == SectionKind::Break
                    || x.name.starts_with("quiet drop")
                    // 構成の雛形の型 2 の「ドラム & ベース・ブレイク」(和音・主旋律を抜いたヴァース。docs/genres/nu-disco.md 13 章)
                    || x.label.contains("ブレイク")
        }) {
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

/// 本場との照合 (30 曲、同じ seed の deep-house・prog-house と同じ指標。docs/genres/nu-disco.md 10 章): ドロップの 4 割以上で
/// 前半 8 小節に主題が無く (prog-house は主題が頭から。deep-house も照合で頭から外したので比べない)、ドロップの上モノの主役は 2 小節のリフの繰り返し (音程 3 種以下・ほかの半分以下、繰り返し 2 小節以下・
/// ほかの 4 分の 1 以下)。最後のドロップは頭から主題が鳴る。`--nocapture` で値と旋法を出す
#[test]
fn nudisco_source() {
    use super::tech_house::{Src, src_metrics};
    use crate::score::SectionKind;
    let n = 30;
    let mut sums = vec![];
    let mut last_theme = 0;
    let mut cut = (0u32, 0u32);
    let mut intro = [0u32; 3];
    // 高域のストリングスの白玉 (`pad2`): (最後のドロップに鳴る曲, 最後のドロップの鳴る小節, 最後のドロップの小節, ほかのドロップの鳴る小節, ほかのドロップの小節)
    let mut high = [0u32; 5];
    // イントロの入り方 (`IntroKind`) の数 (200 曲。曲を作らず構成だけ)
    let mut kinds = std::collections::BTreeMap::<&str, u32>::new();
    for seed in 1..=200 {
        let p = plan_for(Genre::NuDisco.def(), seed, &Options::default());
        *kinds.entry(p.intro.label()).or_default() += 1;
    }
    let share = |k: &str| kinds.get(k).copied().unwrap_or(0) as f64 / 200.0;
    for g in [Genre::NuDisco, Genre::DeepHouse, Genre::ProgHouse] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            m.drops += x.drops;
            m.no_lead += x.no_lead;
            m.heads += x.heads;
            for (a, b) in [
                (&mut m.lead_npb, x.lead_npb),
                (&mut m.lead_pcs, x.lead_pcs),
                (&mut m.lead_loop, x.lead_loop),
                (&mut m.layers, x.layers),
                (&mut m.bass_pcs_bar, x.bass_pcs_bar),
                (&mut m.bass_loop, x.bass_loop),
                (&mut m.intro, x.intro),
                (&mut m.drop_len, x.drop_len),
                (&mut m.peak_len, x.peak_len),
                (&mut m.secs, x.secs),
            ] {
                *a += b / f;
            }
            if g == Genre::NuDisco {
                // イントロ (先頭のセットアップ 8 小節の後の曲としてのイントロ) の長さ 0 / 8 / 16 小節
                let len: u32 = s
                    .sections
                    .iter()
                    .filter(|x| x.kind == SectionKind::Intro)
                    .map(|x| x.bars)
                    .sum();
                intro[(len / 8).min(2) as usize] += 1;
                // ドロップの裏拍のカッティング: ギター (`gtr`) が 8 分の裏を打つ小節 / ドロップの小節
                let ev = stats::expand(&s, "gtr");
                for d in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
                    let a = (d.at - 1) as f64 * 4.0;
                    let bars: std::collections::BTreeSet<u32> = ev
                        .iter()
                        .filter(|v| v.beat >= a && v.beat < a + d.bars as f64 * 4.0)
                        .filter(|v| (v.beat.rem_euclid(1.0) - 0.5).abs() < 0.01)
                        .map(|v| (v.beat / 4.0) as u32)
                        .collect();
                    cut.0 += bars.len() as u32;
                    cut.1 += d.bars;
                }
                let last = s
                    .sections
                    .iter()
                    .rfind(|x| x.kind == SectionKind::Drop)
                    .unwrap();
                let hb: std::collections::BTreeSet<u32> = stats::expand(&s, "pad2")
                    .iter()
                    .map(|v| (v.beat / 4.0) as u32 + 1)
                    .collect();
                for d in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
                    let on = (d.at..d.at + d.bars).filter(|b| hb.contains(b)).count() as u32;
                    let i = if d.at == last.at { 1 } else { 3 };
                    high[i] += on;
                    high[i + 1] += d.bars;
                    if d.at == last.at {
                        high[0] += (on > 0) as u32;
                    }
                }
                let a = (last.at - 1) as f64 * 4.0;
                last_theme += (stats::expand(&s, "lead")
                    .iter()
                    .filter(|v| v.beat >= a && v.beat < a + 32.0)
                    .count()
                    > 8) as u32;
            }
        }
        println!(
            "{g:?}: 前半に主題の無いドロップ {}/{}、ドロップの上モノの主役 {:.2} 音/小節・音程 {:.1} 種・繰り返し {:.1} 小節、上モノの層 {:.2}、\
             ベースの 1 小節の音程 {:.2} 種・繰り返し {:.1} 小節、最初のドロップまで {:.1} 小節・ドロップの長さ {:.1}・最長の山 {:.1}・曲 {:.0} 秒、旋法 {scales:?}",
            m.no_lead,
            m.drops,
            m.lead_npb,
            m.lead_pcs,
            m.lead_loop,
            m.layers,
            m.bass_pcs_bar,
            m.bass_loop,
            m.intro,
            m.drop_len,
            m.peak_len,
            m.secs,
        );
        sums.push(m);
    }
    let (t, others) = (sums[0], &sums[1..]);
    let all = |f: &dyn Fn(&Src) -> bool| others.iter().all(f);
    let checks = [
        (
            "前半に主題の無いドロップ",
            // deep-house も照合で頭から外した (prog-house だけと比べる)。構成の雛形の後: 割合はドロップの行の数と長さで決まるので、
            // 宣言どおりに数えた「頭から外す行」の 9 割以上で見る (docs/genres/nu-disco.md 13 章)
            t.heads > 0.0
                && t.no_lead >= 0.9 * t.heads
                && others[1].no_lead / others[1].drops < 0.2,
        ),
        (
            "ドロップの上モノの主役の音程",
            t.lead_pcs <= 3.0 && all(&|o| o.lead_pcs >= 2.0 * t.lead_pcs),
        ),
        (
            "ドロップの上モノの主役の繰り返し",
            t.lead_loop <= 2.0 && all(&|o| o.lead_loop >= 4.0 * t.lead_loop),
        ),
        ("最後のドロップの頭の主題", last_theme == n as u32),
        // ユーザーの仕様 (docs/genres/nu-disco.md 11 章): ドロップの裏拍にギターのカッティングに似せた短い和音
        ("ドロップの裏拍のカッティング", cut.0 == cut.1),
        // イントロは 8 か 16 小節が標準、無し (セットアップから直接) は 1 割未満
        (
            "イントロ無し",
            intro[0] * 10 < n as u32 && intro[1] > 0 && intro[2] > 0,
        ),
        // 高域のストリングスの白玉 (`pad2`。ブラスの代わり、12 章): 全曲の最後のドロップで鳴り、最後のドロップの 4 割以上の小節
        (
            "高域のストリングス",
            high[0] == n as u32 && high[1] * 10 >= high[2] * 4,
        ),
        // イントロの入り方: ドラムとベースから 55 %・フィルタで開く 30 % (12 章。200 曲で ±8 %)
        (
            "イントロの入り方",
            (share("drums first") - 0.55).abs() <= 0.08
                && (share("filter open") - 0.3).abs() <= 0.08,
        ),
    ];
    println!(
        "ドロップの裏拍のカッティング {}/{} 小節、イントロ 0 / 8 / 16 小節 {intro:?}、入り方 (200 曲) {kinds:?}、高域のストリングス {high:?}",
        cut.0, cut.1
    );
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?} / {others:?}");
}
