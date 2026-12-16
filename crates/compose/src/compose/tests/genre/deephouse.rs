//! deephouse 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use std::collections::BTreeSet;

pub(super) const LIMITS: Limits = Limits {
    // ディープハウスは短調・ドリアの m7 の響きが主 (docs/genres.md「ディープハウス」)。長調は 2 割
    minor_max: 0.9,
    // キックのキレ: -5.1 → -6.2、-10.3 → -7.5、270 → 245
    kick: Some((-5.7, -8.8, 258.0)),
    ..Limits::DEFAULT
};

/// ディープハウスらしい音 (docs/sound_design.md「ディープハウス」): ハット・シェイカー・ベース・パーカッション・スタブは 16 分の
/// スウィング 58〜62 % (house の 54〜58 % より強い)、キック・クラップはストレート。キックは柔らかく丸い (頭 80 Hz 以上から
/// 120 ms で 40〜58 Hz、−20 dB まで 200〜500 ms、クリックが house より弱い = 2k〜8 kHz の割合が house より低い)、
/// ハットは暗め (重心 10.5 kHz 以下)。スタブは中域 (重心 300〜3000 Hz)、サブ寄りのベースは 120 Hz 以下が主。
/// パッド・リードのリバーブは短め (size 0.75 以下)
#[test]
fn deephouse_sound() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let mut swung_bass = 0;
    for &seed in &seeds {
        let s = generate(Genre::DeepHouse, seed, &Options::default());
        for t in ["hat", "shaker", "bass", "perc", "chords"] {
            let Some(sw) = swing_of(&s, t) else {
                if matches!(t, "hat" | "shaker") {
                    bad.push(format!("{seed} {t}: 16 分の裏が無い"));
                }
                continue;
            };
            swung_bass += (t == "bass") as usize;
            if !(58.0..=62.0).contains(&sw) {
                bad.push(format!("{seed} {t}: スウィング {sw:.1}%"));
            }
        }
        for t in ["kick", "clap"] {
            if swing_of(&s, t).is_some_and(|x| (x - 50.0).abs() > 0.1) {
                bad.push(format!("{seed} {t}: ストレートでない"));
            }
        }
        for t in s
            .tracks
            .iter()
            .filter(|t| matches!(t.name.as_str(), "pad" | "lead"))
        {
            for f in &t.fx {
                if let FxSpec::Reverb(r) = f
                    && r.size > 0.75
                {
                    bad.push(format!("{seed} {}: リバーブ {}", t.name, r.size));
                }
            }
        }
    }
    println!("ベースにスウィング {swung_bass} / {}", seeds.len());
    if swung_bass * 2 < seeds.len() {
        bad.push(format!("ベースにスウィング {swung_bass}"));
    }
    let s = generate(Genre::DeepHouse, seeds[0], &Options::default());
    let house = generate(Genre::PianoHouse, seeds[0], &Options::default());
    let one =
        |s: &Score, t: &str| hit_feats(&solo_pcm(s, t, "x:1 | .:1", Follow::None, 0).unwrap());
    let (k, hk, h) = (one(&s, "kick"), one(&house, "kick"), one(&s, "hat"));
    let st = hit_feats(
        &solo_pcm(
            &s,
            "chords",
            "[1 3 5 7 9]:8 .:8 .:4 .:2 | .:1",
            Follow::Chord,
            0,
        )
        .unwrap(),
    );
    let sub = generate(
        Genre::DeepHouse,
        (1..40)
            .find(|&x| {
                plan_for(Genre::DeepHouse.def(), x, &Options::default())
                    .kit
                    .bass
                    != "bass_tech"
            })
            .unwrap(),
        &Options::default(),
    );
    let b = hit_feats(&solo_pcm(&sub, "bass", "1:4 .:4 .:2 | .:1", Follow::Root, -2).unwrap());
    println!("kick {k:?}\nhouse kick {hk:?}\nhat {h:?}\nstab {st:?}\nbass {b:?}");
    if k.f0[0] < 80.0
        || !(40.0..=58.0).contains(&k.f0[3])
        || !(200.0..=500.0).contains(&k.t20_ms)
        || k.bands[3] >= hk.bands[3]
    {
        bad.push(format!(
            "キック {:?} / {} ms / {:?}",
            k.f0, k.t20_ms, k.bands
        ));
    }
    if h.centroid > 10_500.0 {
        bad.push(format!("ハットの重心 {:.0} Hz", h.centroid));
    }
    if !(300.0..=3000.0).contains(&st.centroid) {
        bad.push(format!("スタブの重心 {:.0} Hz", st.centroid));
    }
    if b.bands[0] < -3.0 {
        bad.push(format!("サブ寄りのベース {:?}", b.bands));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// コードのトラック (1 小節の clip を前提) の和音のトークンを、鳴る小節のコードで読んだ MIDI の組にする (小節, 音)。
/// 転調しない曲用 (キーは曲頭のもの)
fn stab_chords(s: &Score) -> Vec<(u32, Vec<i32>)> {
    use crate::score::{Token, Transform, degree_to_midi};
    let (root, scale) = (s.key[0].root.midi, s.key[0].scale);
    let chord_at = |bar: u32, beat: f64| {
        let cp = s.chords.iter().rfind(|c| c.at <= bar)?;
        let cs = cp.prog.0.get((bar - cp.at) as usize)?;
        Some(cs[((beat / 4.0 * cs.len() as f64) as usize).min(cs.len() - 1)].resolve(scale))
    };
    let mut out = vec![];
    let Some(t) = s.tracks.iter().find(|t| t.name == "chords") else {
        return out;
    };
    for p in t.clips.iter().filter(|p| p.param.is_none()) {
        let Some(seq) = &s.clips[&p.clip].notes else {
            continue;
        };
        let tf = Transform {
            transpose: p.transpose,
            octave: p.octave,
            follow: p.follow,
        };
        for k in 0..p.loops {
            let bar = p.at.bar + k;
            let mut pos = 0.0;
            for tok in &seq.0 {
                match tok {
                    Token::Note { pitches, dur, .. } => {
                        if pitches.len() > 1
                            && let Some(c) = chord_at(bar, pos)
                        {
                            let v = pitches
                                .iter()
                                .map(|&x| degree_to_midi(x, root, scale, Some(&c), tf))
                                .collect();
                            out.push((bar, v));
                        }
                        pos += dur;
                    }
                    Token::Rest { dur } => pos += dur,
                    Token::Bar => {}
                }
            }
        }
    }
    out
}

/// ディープハウスの形 (20 曲、docs/genres.md「ディープハウス」): 118〜125 BPM、短調系 (3 度が短い) が 6 割以上、
/// 転調しない、セットアップ 8 小節と 8 小節単位のセクション、ブレイクがある。コードのスタブは 4 和音以上 (7 度・9 度) が
/// 8 割以上で、9 度は根音の半音上 (短 9 度) にならない。最後のドロップにスタブとパッドが揃う。
/// テックハウス寄り (ベースが bass_tech) の曲が 1〜5 割
#[test]
fn deephouse_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut minor, mut tech, mut four, mut stabs) = (0, 0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::DeepHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(118.0..=125.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        minor += (s.key[0].scale.semis(2) == 3) as u64;
        tech += (plan_for(Genre::DeepHouse.def(), seed, &Options::default())
            .kit
            .bass
            == "bass_tech") as u64;
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if !s.sections.iter().any(|x| x.kind == SectionKind::Break) {
            bad.push(format!("{seed}: ブレイクが無い"));
        }
        // スタブの和音ごとに、音の種類の数と最低音 (根音) からの短 9 度
        for (bar, v) in stab_chords(&s) {
            let lo = *v.iter().min().unwrap();
            let pcs: BTreeSet<i32> = v.iter().map(|m| m.rem_euclid(12)).collect();
            stabs += 1;
            four += (pcs.len() >= 4) as u64;
            if v.iter().any(|m| m - lo == 13) {
                bad.push(format!("{seed}: {bar} 小節目のスタブに短 9 度 {v:?}"));
                break;
            }
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["chords", "pad"] {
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
    println!("短調系 {minor} / {n}、テックハウス寄り {tech}、4 和音以上のスタブ {four} / {stabs}");
    if minor * 10 < n * 6 || !(2..=10).contains(&tech) || four * 10 < stabs * 8 {
        bad.push(format!(
            "短調系 {minor}、テック {tech}、4 和音 {four} / {stabs}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合 (30 曲、同じ seed の prog-house・future-house と tech-house の指標 `src_metrics` で比べる。
/// docs/genres/deep-house.md): ドロップの 3 割以上で前半 8 小節に主題が無く (ほかの 2 つは主題が頭から)、その頭は 9 度のスタブ
/// (1 小節に 2 発以上) のヴァンプ。ベースはキックと同じ拍より 8 分の裏が多い (キックの間)、裏のオープンハット、
/// 最初のドロップまで 16 小節以上 (DJ 向けの長いイントロ)、ブレイクがある。`--nocapture` で値と旋法を出す
#[test]
fn deep_house_source() {
    use super::tech_house::{Src, src_metrics};
    let n = 30;
    let mut sums = vec![];
    // nu-disco・piano-house は照合でドロップの頭がリフになったので比べない (prog-house に替えた。docs/genres/nu-disco.md 10.6)
    for g in [Genre::DeepHouse, Genre::ProgHouse, Genre::FutureHouse] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            m.drops += x.drops;
            m.no_lead += x.no_lead;
            for (a, b) in [
                (&mut m.lead_npb, x.lead_npb),
                (&mut m.lead_pcs, x.lead_pcs),
                (&mut m.lead_loop, x.lead_loop),
                (&mut m.layers, x.layers),
                (&mut m.bass_npb, x.bass_npb),
                (&mut m.bass_on_kick, x.bass_on_kick),
                (&mut m.bass_off8, x.bass_off8),
                (&mut m.perc, x.perc),
                (&mut m.ohat, x.ohat),
                (&mut m.stabs, x.stabs),
                (&mut m.intro, x.intro),
                (&mut m.outro, x.outro),
                (&mut m.drop_len, x.drop_len),
                (&mut m.breaks, x.breaks),
                (&mut m.secs, x.secs),
            ] {
                *a += b / f;
            }
        }
        println!(
            "{g:?}: 前半に主題の無いドロップ {}/{}、主題 {:.2} 音/小節・音程 {:.1} 種・繰り返し {:.1} 小節、上モノの層 {:.2}、\
             ベース {:.2} 音/小節・キックと同じ拍 {:.2}・8 分の裏 {:.2}、パーカッション {:.1}/小節、裏のオープンハット {:.2}、\
             スタブ {:.2}/小節、最初のドロップまで {:.1} 小節・アウトロ {:.1}・ドロップの長さ {:.1}・ブレイク {:.1} 個・曲 {:.0} 秒、旋法 {scales:?}",
            m.no_lead,
            m.drops,
            m.lead_npb,
            m.lead_pcs,
            m.lead_loop,
            m.layers,
            m.bass_npb,
            m.bass_on_kick,
            m.bass_off8,
            m.perc,
            m.ohat,
            m.stabs,
            m.intro,
            m.outro,
            m.drop_len,
            m.breaks,
            m.secs,
        );
        sums.push(m);
    }
    let (t, others) = (sums[0], &sums[1..]);
    let checks = [
        (
            "前半に主題の無いドロップ",
            t.no_lead / t.drops >= 0.3 && others.iter().all(|o| o.no_lead / o.drops < 0.2),
        ),
        ("ドロップのスタブ", t.stabs >= 2.0),
        ("ベースはキックの間", t.bass_off8 > t.bass_on_kick),
        ("裏のオープンハット", t.ohat >= 0.99),
        ("イントロ", t.intro >= 16.0),
        ("ブレイク", t.breaks >= 1.0),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?} / {others:?}");
}
