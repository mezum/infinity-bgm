//! 編曲: セクションごとのパートの抜き差し・フィル・ライザー・オートメーション

use super::Part::*;
use super::{
    Builder, Family, GenreDef, Part, Plan, REST, Rng, SOUND_BPM, Sec, backing, climax_block,
    ending, form, rhythm, sound, transition,
};
use crate::fx::{FilterFx, FxSpec};
use crate::score::SectionKind;
use crate::synth::FilterMode;

/// 伴奏・ドラムのパターン clip。度数は follow: root / chord で読む (コード・アルペジオの型は [`backing::CHORDS`]・[`backing::ARPS`])
pub(super) const PATTERNS: &[(&str, &str)] = &[
    ("four", "x x x x"),
    ("four_stop", "x x x ."),
    // 転調の直前の小節にベースが無いとき (ビルドの後半・落ちサビ): 準備の和音の根音を 4 分で最後の拍まで
    ("mod_bass", "1:4 1 1 1"),
    ("downbeat", "x . . ."),
    ("hit", "x:1"),
    ("backbeat", ". x . x"),
    ("on3", ". . x ."),
    ("offbeat", ".:8 x . x . x . x"),
    ("eighths", "x:8 x@70 x x@70 x x@70 x x@70"),
    (
        "sixteenths",
        "x:16 x@55 x@80 x@55 x x@55 x@80 x@55 x x@55 x@80 x@55 x x@55 x@90 x@60",
    ),
    // ユーロビートのハット: 1 拍に 16 分でクローズ 2 つ・(オープンは ohat の offbeat)・休み (docs/genres.md 4.4)
    ("euro_hat", "x:16 x@75 . . x x@75 . . x x@75 . . x x@75 . ."),
    (
        "shaker",
        ".:16 x@70 x@95 x@80 . x@70 x@95 x@80 . x@70 x@95 x@80 . x@70 x@95 x@80",
    ),
    ("fill", ".:2 x:16 x@80 x@90 x@100 x@90 x@105 x@115 x@127"),
    (
        "fill_bar",
        "x:16 x@60 x@70 x@60 x@75 x@70 x@80 x@75 x@90 x@85 x@95 x@90 x@105 x@100 x@115 x@127",
    ),
    ("perc_house", ".:8 . . x . . x . | .:8 . . . . x . x"),
    ("perc_trance", ".:16 . . x . . . . . . x . . . x ."),
    ("perc_tribal", "x:16 . . x . . x . . . x . . x . ."),
    // ベース (follow: root)。リズムパターンの本体は rhythm.rs の BASS
    ("tri_half", "1:2 5,"),
    ("bass_hit", "1:2 .:2"),
    // コード・アルペジオの型は backing.rs
    // アウトロのキメ (3+3+2)
    ("kime", "x:4. x x:4"),
    ("bass_kime", "1:4. 1 1:4"),
    ("chord_kime", "[1 3 5]:4. [1 3 5] [1 3 5]:4"),
    // 最後のサビの前のキメの別の型 (全休止・タム回し): 頭の 1 発で和音を伸ばす (全休止はギャップが最後の拍を閉じる)
    ("hold_kime", "x:4 .:2."),
    ("bass_hold_kime", "1:1"),
    ("chord_hold_kime", "[1 3 5]:1"),
    // --- テクノ ---
    // パーカッション: 3/16 の周期のリム・タム / 8 分のライド (表を弱く)
    ("perc_techno", "x:16 . . x . . x . . x . . x . . ."),
    // --- サイケデリックトランス (テクノのパーカッションの候補にも) ---
    // パーカッション: トライバルの 16 分のシンコペーション / ギャロップ
    ("perc_psy", ".:16 . x . . x@70 . x . . x . x@70 . x ."),
    ("perc_psy2", "x:16 . x x . . x . x . x x . . x ."),
    // --- ディープハウス ---
    // パーカッション: リムの 3-3-4 (16 分。スウィングが掛かる)
    ("perc_deep", ".:16 . . x . . x . . . x . . . x@70 ."),
    ("ride_eighths", "x:8@60 x x@60 x x@60 x x@60 x"),
    // --- ダブステップ (docs/genres.md「ダブステップ」) ---
    // ハーフタイムのキック: 1 拍目 + 3 拍目の裏の「遅れた」キック / 4 拍目の裏 (`melodicdubstep::half_time` が four と差し替える)
    ("dub_kick", "x:16 . . . . . . . . . x@85 . . . . ."),
    ("dub_kick4", "x:16 . . . . . . . . . . . . . x@80 ."),
    // 裏のオープンハット (4 拍目の裏だけ。ハウスの 8 分裏の代わり)
    ("dub_ohat", ".:2. .:8 x:8"),
    // パーカッション: リムの 2・4 拍目の裏 / 4 拍目の 3 連
    ("perc_dub", ".:16 . . . . . x . . . . . . . x@80 ."),
    // --- シンセウェーブ (docs/genres.md「シンセウェーブ」) ---
    // ヴァースのキック: 1・3 拍 + 小節の最後の 16 分 (`synthwave::verse_beat` が four と差し替える)
    ("sw_kick", "x:16 . . . . . . . x . . . . . . x@80"),
    // 2 小節目の終わりに 32 分のハットのフリック (16 分のハットの 2 小節周期)
    (
        "sw_hat",
        "x:16 x@60 x@80 x@60 x x@60 x@80 x@60 x x@60 x@80 x@60 x x@60 x@85 x@60 | x:16 x@60 x@80 x@60 x x@60 x@80 x@60 x x@60 x@80 x@60 x x@60 x:32@55 x@65 x@80 x@95",
    ),
    // パーカッション: 2・4 拍のタンバリン (16 分の装飾付き) / 8 分の裏
    ("perc_sw", ".:4 x:16 . x@60 . .:4 x:16 . x@60 ."),
    ("perc_sw2", ".:8 x@70 . x . x@70 . x"),
    ("perc_dub_trip", ".:2. x:8t@70 x@85 x"),
    // --- テックハウス: 16 分のシンコペーションの密なパーカッション (コンガ・リム。スウィングが掛かる) ---
    (
        "perc_tech",
        ".:16 . x . x@70 . . x . . x . x@70 . x@80 . | .:16 . x . . x@70 . x . . x . . x@70 x .",
    ),
    ("perc_tech2", "x:16@70 . . x . . x . . x@70 . x . . x ."),
    (
        "perc_tech3",
        ".:16 x@60 . x . x@60 . x . x@60 . x . x@60 x .",
    ),
];

pub fn filter(mode: FilterMode, cutoff: f32) -> FxSpec {
    FxSpec::Filter(FilterFx {
        mode,
        cutoff,
        ..Default::default()
    })
}

/// セクションごとのパートの抜き差し・フィル・オートメーション
pub(super) fn arrange(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
    backing::define(b);
    for &(name, text, ..) in rhythm::BASS {
        b.notes(name, text);
    }
    for &(name, text, _) in rhythm::DRUMS {
        b.notes(name, text);
    }
    sound::define_tracks(b, p);
    // 上物の音色の型 (専用の乱数。オートメーション・音量の基準を書く前に)
    sound::uppers::apply(b, p);
    // サイドチェインコンプのリリース (ms) は音作りをした SOUND_BPM での値。拍に対する戻り方が同じになるよう
    // テンポで伸縮する (120 BPM で 1.2 倍、160 BPM で 0.9 倍)
    for t in &mut b.tracks {
        for f in &mut t.fx {
            if let FxSpec::Comp(c) = f
                && !c.source.is_empty()
            {
                c.release = (c.release * (SOUND_BPM / p.bpm) as f32).round();
            }
        }
    }
    for (i, s) in p.secs.iter().enumerate() {
        let next = p.secs.get(i + 1).map(|x| x.part);
        if p.genre.family == Family::Chip {
            chip_section(b, p, s, next, rng);
        } else {
            dance_section(b, p, s, next, rng);
        }
    }
    // セットアップのベースは次のセクションのベースに合わせるので、それを置いた後に
    ending::setup_bass(b, p);
    ending::setup_pad(b, p);
    form::vary(b, p);
    transition::transitions(b, p);
    transition::orch_hits(b, p);
    rhythm::accents(b, p);
    // ダブステップのハーフタイム・シンセウェーブのヴァースのキックなど (`Hooks::rework`)
    if let Some(f) = p.genre.hooks.rework {
        f(b, p);
    }
    // ドロップ・ヴァースのドラムの刻みを曲ごとに選ぶ (docs/sound_design.md「ドラムの刻みの変種」)
    rhythm::drum_grooves(b, p);
}

/// ブレイク明けのビルドでキックをフェードインする型と重み。None のジャンルは使わない (今はトランスだけ)
fn kick_fade_weights(g: &'static GenreDef) -> Option<&'static [(KickFade, f64)]> {
    // ブレイク (キック無し) の直後のビルドは必ずフェードインする (ダンス系の全ジャンル。ユーロビート・チップチューンは
    // ブレイクの後にビルドが無い)。ハイパスで低域を抜いた状態から戻す型は 4 つ打ちのキックの定番
    match g.family {
        Family::Dance => Some(&[(KickFade::HpVolume, 0.6), (KickFade::Hp, 0.4)]),
        _ => None,
    }
}

/// キックのフェードインの型
#[derive(Clone, Copy, Debug, PartialEq)]
enum KickFade {
    /// ハイパスを開き (400 Hz → 元の 30 Hz) ながら音量も上げる (4 割 → 元の音量)
    HpVolume,
    /// ハイパスだけ (音量はそのまま。低域が戻ってくる)
    Hp,
}

/// ブレイクの直後のビルドで、キックを高域だけの薄い音から少しずつ低域まで戻し、次のセクション (ドロップ) の頭で
/// 元の音に戻す (キックの `fx.eq.hp` と `volume` のオートメーション。ビルドの長さに合わせる)。
/// キックを検出元にする `comp` はハイパス後の信号で検出するので自然に浅くなるが、`duck` (キック・ゴーストキックの
/// ノート頭で決まった形に下げる) はキックの大きさに依らないので、同じ区間で深さも 35% → 元の深さに上げる。
/// 型はシードで選ぶ (`kick_fade_weights`)。使った型を返す
fn kick_fade_in(b: &mut Builder, p: &Plan, s: &Sec) -> Option<KickFade> {
    let w = kick_fade_weights(p.genre)?;
    let i = p.secs.iter().position(|x| x.at == s.at)?;
    if i == 0 || p.secs[i - 1].part != Break {
        return None;
    }
    let kind = *Rng::new(p.seed, &format!("kick-fade{}", s.at)).weighted(w);
    let (a, n, e) = (s.at, s.bars, s.end());
    let back = e <= p.bars;
    let kick = b.tracks.iter().find(|t| t.name == "kick")?;
    let hp = kick
        .fx
        .iter()
        .find_map(|f| match f {
            FxSpec::Eq(q) => Some(q.hp),
            _ => None,
        })
        .unwrap_or(30.0);
    b.sweep("kick", "fx.eq.hp", a, n, 400.0, hp);
    if back {
        b.hold("kick", "fx.eq.hp", e, hp);
    }
    if kind == KickFade::HpVolume {
        b.ramp("kick", "volume", a, n, REST * 0.4, REST, false);
        if back {
            b.hold("kick", "volume", e, REST);
        }
    }
    let ducks: Vec<(String, f32)> = b
        .tracks
        .iter()
        .filter_map(|t| {
            t.fx.iter().find_map(|f| match f {
                FxSpec::Duck(d) if matches!(d.source.as_str(), "kick" | "kick_sc") => {
                    Some((t.name.clone(), d.depth))
                }
                _ => None,
            })
        })
        .collect();
    let r3 = |x: f32| (x * 1000.0).round() / 1000.0;
    for (t, d) in ducks {
        let d = r3(d);
        b.ramp(&t, "fx.duck.depth", a, n, r3(d * 0.35), d, false);
        if back {
            b.hold(&t, "fx.duck.depth", e, d);
        }
    }
    Some(kind)
}

/// セクション `s` の直前のセクションの最後の小節で鳴っているベースのパターン (小節頭から整数小節の配置。
/// フィル・キメ・アプローチの飾りは除き、4 小節目の終わりを空けた版 `*_f` は元の型に戻す)
fn prev_bass(b: &Builder, p: &Plan, s: &Sec) -> Option<String> {
    let i = p.secs.iter().position(|x| x.at == s.at)?;
    let prev = p.secs.get(i.checked_sub(1)?)?;
    // 雛形の行がベースを抜くセクションの後は、鳴っていないものとして扱う (`GenreDef::setup_follow` のジャンル。trap のイントロ)
    if p.genre.setup_follow
        && form::plays_of(p, prev).is_some_and(|x| !x.contains(&form::Role::Bass))
    {
        return None;
    }
    let last = prev.end() - 1;
    let t = b.tracks.iter().find(|t| t.name == "bass")?;
    t.clips
        .iter()
        .filter(|pl| pl.param.is_none() && pl.at.beat == 1.0)
        .filter(|pl| {
            let body = b.clips[&pl.clip].body_len() / 4.0;
            body.fract() == 0.0 && pl.at.bar <= last && last < pl.at.bar + pl.loops * body as u32
        })
        .map(|pl| pl.clip.trim_end_matches("_f").to_string())
        .find(|c| !c.starts_with("fill_") && !c.ends_with("kime") && b.clips.contains_key(c))
}

/// 8 小節ブロックの終わりのフィル (docs 6: 4/8 小節単位の小技)
fn fills(b: &mut Builder, s: &Sec, next: Option<Part>, rng: &mut Rng, p: f64) {
    let mut bar = s.at + 7;
    while bar < s.end() {
        let last = bar == s.end() - 1;
        let into_peak = last && matches!(next, Some(Drop | Riff));
        if into_peak || rng.chance(p) {
            b.put("snare", "fill", bar, 1);
        }
        bar += 8;
    }
}

/// ブレイクのパッドの幅 (元の幅に対する倍率)
const BREAK_WIDTH: f32 = 1.15;

fn dance_section(b: &mut Builder, p: &Plan, s: &Sec, next: Option<Part>, rng: &mut Rng) {
    let g = p.genre;
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    let backbeat = if g.family == Family::Euro {
        "snare"
    } else {
        "clap"
    };
    let house = g.arrange.house;
    let pad = if house { "pad7" } else { "pad" };
    // ハットの刻み: ユーロビートはクローズ 2 つ + オープン + 休み (C C O -) が基本形、落ち着かせる所は
    // 拍頭のクローズ + 裏のオープン (8 分)。他のジャンルは 16 分 / 8 分の連打
    let (hat16, hat8) = if g.family == Family::Euro {
        ("euro_hat", "four")
    } else {
        ("sixteenths", "eighths")
    };
    match s.part {
        // DJ 用: 1 小節目からキックとハットでビートを明示する
        Setup => ending::dance_setup(b, p, s, backbeat),
        Intro => ending::dance_intro(b, p, s, backbeat, pad),
        Verse => {
            b.put("kick", "four", a, n);
            b.put(backbeat, "backbeat", a, n);
            // ヴァースのハットは 8 分 (ハウスは 16 分をシェイカーが刻む。120 BPM 台のハウスの定番の組み合わせ)
            b.put("hat", "eighths", a, n);
            b.put("ohat", "offbeat", a, n);
            let pa = if n > 8 { a + 8 } else { a };
            b.put("perc", k.perc, pa, e - pa);
            if house {
                b.put("shaker", "shaker", a, n);
            }
            rhythm::put_bass(b, p, s, "bass", a, n);
            if let Some(f) = g.hooks.verse {
                f(b, p, s);
            } else {
                b.put("chords", k.chords, a, n);
                b.put("pad", pad, a, n);
                b.hold("pad", "filter.cutoff", a, 2500.0);
            }
            fills(b, s, next, rng, 0.5);
        }
        Build | BMelo => {
            // 歌もの型のビルドは B メロ (ユーロビートの B メロと同じ編曲: ロール・長いライザー・キックのフェードイン無し)。
            // 雛形の行が `Trick::Build` ならビルド
            let bmelo = s.bmelo(g);
            let last = e - 1;
            b.put("kick", "four", a, n - 1);
            b.put("kick", "four_stop", last, 1);
            b.put("hat", hat16, a + half, n - half);
            b.put("ohat", "offbeat", a, half);
            // ビルド: 直前のセクションの最後の小節でベースが鳴っていれば、同じパターンのままビルドの最後まで続ける
            // (スネアロールの間にベースが急に消えると違和感がある。ロールに合わせて細かくはしない)。
            // 直前にベースが無ければ前半だけビルドのパターン (後半のロールはベース無し)
            match prev_bass(b, p, s).filter(|_| s.part == Build) {
                Some(c) => b.put("bass", &c, a, n),
                None => rhythm::put_bass(b, p, s, "bass", a, if bmelo { n - 1 } else { half }),
            }
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 1200.0, 7000.0);
            // ビルド: パッドのリバーブを深くしていき、次のセクション (ドロップ) の頭でドライ寄りに戻す
            b.ramp("pad", "fx.reverb.mix", a, n, REST, 0.45, false);
            if e <= p.bars {
                b.hold("pad", "fx.reverb.mix", e, REST);
            }
            if g.arrange.build_arp {
                b.put("arp", k.arp, a, n);
                b.sweep("arp", "filter.cutoff", a, n, 1500.0, 7000.0);
                // アルペジオのディレイも増やしていく
                b.ramp("arp", "fx.delay.mix", a, n, REST, 0.4, false);
                if e <= p.bars {
                    b.hold("arp", "fx.delay.mix", e, REST);
                }
            }
            // ニューディスコ: ビルドの最後の小節の後半でストリングスが駆け上がってドロップへ
            if bmelo {
                b.put("snare", "backbeat", a, n - 1);
                b.put("chords", k.chords, a + half, n - half - 1);
                b.put("snare", "fill_bar", last, 1);
                let r = riser(b, 4);
                b.put("riser", &r, e - 4, 1);
                // ライザーのフェイザーを上へ掃引する
                b.sweep("riser", "fx.phaser.freq", e - 4, 4, 400.0, 6000.0);
            } else {
                kick_fade_in(b, p, s);
                // テクノ: ビルドでスタブのフィルタを開き、アシッドのベースも開いていく
                if let Some(f) = g.hooks.build {
                    f(b, p, s);
                }
                // スネアロール (4 分 → 8 分 → 16 分 → 32 分) + クレッシェンド + HPF を開く + ピッチを上げる (docs 1.4 / 2.4)
                // 16 小節のビルドは前半をロール無しの溜めにして、ロールとライザーは最後の 8 小節 (docs/structure.md)
                let (a, n) = (e - n.min(8), n.min(8));
                let roll = roll(b, n);
                b.put("snare", &roll, a, n);
                b.ramp("snare", "volume", a, n, 0.06, 0.32, false);
                b.ramp("snare", "fx.filter.cutoff", a, n, 300.0, 4000.0, true);
                b.ramp("snare", "tune", a, n, 0.0, 7.0, false);
                b.ramp("snare", "fx.reverb.mix", a, n, 0.1, 0.35, false);
                let r = riser(b, n);
                b.put("riser", &r, a, 1);
                b.sweep("riser", "fx.phaser.freq", a, n, 400.0, 6000.0);
                // 次のセクションのフィルのために戻す
                if e <= p.bars {
                    b.hold("snare", "volume", e, REST);
                    b.hold("snare", "fx.filter.cutoff", e, 200.0);
                    b.hold("snare", "tune", e, 0.0);
                    b.hold("snare", "fx.reverb.mix", e, REST);
                }
            }
        }
        Drop | Riff => {
            b.put("crash", "hit", a, 1);
            if n > 8 {
                b.put("crash", "hit", a + 8, 1);
            }
            if g.arrange.fall {
                b.put("fall", "hit", a, 1);
            }
            b.put("kick", "four", a, n);
            b.put(backbeat, "backbeat", a, n);
            b.put("hat", hat16, a, n);
            b.put("ohat", "offbeat", a, n);
            let pa = if house || n <= 8 { a } else { a + 8 };
            // パーカッションは後半から (最高音が前半にあればそのブロックから)。主題を崩して上がった最後のドロップは
            // 最高音が後ろへ移るので頭から (最後のドロップを最も厚く保つ)
            let last_climb = p.climbed
                && p.secs
                    .iter()
                    .rfind(|x| x.kind() == SectionKind::Drop)
                    .is_some_and(|x| x.at == a);
            let pa = if last_climb { a } else { pa };
            let pa = p.peaks.get(&a).map_or(pa, |&c| pa.min(a + (c - a) / 8 * 8));
            b.put("perc", k.perc, pa, e - pa);
            if house {
                b.put("shaker", "shaker", a, n);
            }
            rhythm::put_bass(b, p, s, "bass", a, n);
            if g.family != Family::Euro {
                // コードを支える薄いパッド (キックでポンピング)
                b.put("pad", pad, a, n);
                b.hold("pad", "filter.cutoff", a, 3000.0);
            }
            let cb = climax_block(b, p, s);
            if let Some(f) = g.hooks.drop {
                f(b, p, s, cb);
            } else {
                b.put("chords", k.chords, a, n);
                if g.family == Family::Euro {
                    b.put("pad", pad, a, n);
                }
                if cb != Some(a) {
                    b.hold("pad", "filter.cutoff", a, 4000.0);
                }
                let ha = if s.idx > 0 || s.part == Riff {
                    a
                } else {
                    a + half
                };
                if s.part == Drop {
                    b.put("arp", k.arp, ha, e - ha);
                }
            }
            // リードのディレイ: ドロップ中は控えめ、最後の小節の後半で「投げる」
            b.hold("lead", "fx.delay.mix", a, REST);
            let env = b.env("delay_throw", "0=-1 2=-1 2=0.5 4=0.5", false);
            b.auto("lead", &env, e - 1, "fx.delay.mix");
            // 投げた後は次のセクションの頭で元に戻す (戻さないと次の配置まで直線で下がり続ける)
            if e <= p.bars {
                b.hold("lead", "fx.delay.mix", e, REST);
            }
            fills(b, s, next, rng, 0.6);
        }
        Break => {
            if g.arrange.fall {
                b.put("fall", "hit", a, 1);
            }
            b.put("pad", pad, a, n);
            // ブレイク: 高域のパッドを重ねて広く明るく。ゴーストキックがあればパッドのポンピングを続ける
            if b.has("pad2") {
                b.put("pad2", "pad", a, n);
            }
            if b.has("kick_sc") {
                b.put("kick_sc", "four", a, n);
            }
            b.sweep("pad", "filter.cutoff", a, n, 300.0, 3500.0);
            // ブレイク: 空間を広げる (パッドのリバーブと幅、主題を弾く鍵盤のリバーブ)。次のセクションで戻す
            let keys = if house { "lead" } else { "keys" };
            b.hold("pad", "fx.reverb.mix", a, 0.45);
            b.hold("pad", "fx.width.amount", a, REST * BREAK_WIDTH);
            b.hold(keys, "fx.reverb.mix", a, 0.38);
            if e <= p.bars {
                // 次がビルドならビルドのランプ (元の値から) が戻す
                if next != Some(Build) {
                    b.hold("pad", "fx.reverb.mix", e, REST);
                }
                b.hold("pad", "fx.width.amount", e, REST);
                b.hold(keys, "fx.reverb.mix", e, REST);
            }
            if g.arrange.break_hat {
                b.put("hat", "offbeat", a + half, n - half);
            }
        }
        AMelo => {
            b.put("kick", "four", a, n);
            b.put("snare", "backbeat", a, n);
            b.put("hat", hat8, a, n);
            b.put("ohat", "offbeat", a, n);
            rhythm::put_bass(b, p, s, "bass", a, n);
            b.put("pad", pad, a, n);
            b.hold("pad", "filter.cutoff", a, 2500.0);
            fills(b, s, next, rng, 0.5);
        }
        // ブリッジ (C メロ): ハーフタイムのドラム (キック 1 拍目・バックビート 3 拍目) とベースの 2 分音符で
        // 減速して聞かせ、最後の 4 小節のライザーとスネアのフィルで次のドロップへ
        Bridge => {
            b.put("kick", "downbeat", a, n);
            b.put(backbeat, "on3", a, n);
            b.put("hat", hat8, a, n);
            b.put("bass", "tri_half", a, n);
            b.put("pad", pad, a, n);
            b.hold("pad", "filter.cutoff", a, 3000.0);
            if g.arrange.bridge_arp {
                b.put("arp", k.arp, a, n);
                b.hold("arp", "filter.cutoff", a, 3000.0);
            }
            b.put("snare", "fill_bar", e - 1, 1);
            let r = riser(b, 4);
            b.put("riser", &r, e - 4, 1);
            b.sweep("riser", "fx.phaser.freq", e - 4, 4, 400.0, 6000.0);
        }
        // 落ちサビ: キック・ベースを抜き、パッド (+ 高域のパッド) と鍵盤の主題だけ。後半にハット、最後にフィル
        Quiet => {
            b.put("pad", pad, a, n);
            b.hold("pad", "filter.cutoff", a, 3500.0);
            if b.has("pad2") {
                b.put("pad2", "pad", a, n);
            }
            if b.has("kick_sc") {
                b.put("kick_sc", "four", a, n);
            }
            b.put("hat", "offbeat", a + half, n - half);
            // 雛形の行が `Trick::Roll` なら最後の 4 小節をスネアロール (4 分 → 32 分) にして山へ。ヴァース / ブレイクの
            // 最後の 4 小節のロール (この match の後) と同じ形
            if n >= 8 && s.tpl.is_some_and(|t| t.has(form::Trick::Roll)) {
                let roll = roll(b, 4);
                b.put("snare", &roll, e - 4, 4);
                b.ramp("snare", "volume", e - 4, 4, 0.12, 0.3, false);
                b.ramp("snare", "fx.filter.cutoff", e - 4, 4, 300.0, 4000.0, true);
                if e <= p.bars {
                    b.hold("snare", "volume", e, REST);
                    b.hold("snare", "fx.filter.cutoff", e, 200.0);
                }
            } else {
                b.put("snare", "fill_bar", e - 1, 1);
            }
            let r = riser(b, 4);
            b.put("riser", &r, e - 4, 1);
            b.sweep("riser", "fx.phaser.freq", e - 4, 4, 400.0, 6000.0);
        }
        Outro => ending::dance_outro(b, p, s, backbeat, pad),
        ThemeA | ThemeB => unreachable!(),
    }
    // 漸進型・グルーヴ型のビルドを通らない山の前: ヴァース / ブレイクの最後の 4 小節を短いスネアロールで山へ
    // (4 分 → 8 分 → 16 分 → 32 分。ライザーは使わない)。最後の小節のフィルの代わり。
    // ロールを使わないジャンル (`groove_roll`) は最後の 1 小節のフィルだけ (ブレイクには `fills` が無いので置く)
    let into_drop = matches!(s.part, Verse | Break)
        && next == Some(Drop)
        && n >= 8
        && matches!(g.form.shape, form::Shape::Progressive | form::Shape::Groove);
    if into_drop && !g.groove_roll && s.part == Break {
        b.put("snare", "fill", e - 1, 1);
    }
    if into_drop && g.groove_roll {
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "snare") {
            t.clips
                .retain(|c| !(c.param.is_none() && c.clip == "fill" && c.at.bar == e - 1));
        }
        let a = e - 4;
        let roll = roll(b, 4);
        b.put("snare", &roll, a, 4);
        b.ramp("snare", "volume", a, 4, 0.12, 0.3, false);
        b.ramp("snare", "fx.filter.cutoff", a, 4, 300.0, 4000.0, true);
        if e <= p.bars {
            b.hold("snare", "volume", e, REST);
            b.hold("snare", "fx.filter.cutoff", e, 200.0);
        }
    }
}

fn chip_section(b: &mut Builder, p: &Plan, s: &Sec, next: Option<Part>, rng: &mut Rng) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    match s.part {
        // 導入・イントロのキックも主題の型に合わせる (`chip_kick`。主題が 4 つ打ちでない曲で食い違わない)
        Setup => {
            let kick = chip_kick(b, p);
            ending::chip_setup(b, s, &kick)
        }
        Intro => {
            let kick = chip_kick(b, p);
            b.put("kick", &kick, a, n);
            b.put("hat", "offbeat", a, n);
            b.put("snare", "backbeat", a, n);
            b.put("tri", "bass_oct", a, n);
        }
        ThemeA | ThemeB => {
            let peak = s.idx > 0;
            let last = p.secs.iter().rev().find(|x| x.kind() == SectionKind::Drop);
            let last = last.is_some_and(|x| x.at == s.at);
            if peak {
                b.put("crash", "hit", a, 1);
            }
            // 最後の山は後半の頭 (8 小節の区切り) にもクラッシュ
            if last && n > 8 {
                b.put("crash", "hit", a + 8, 1);
            }
            let kick = chip_kick(b, p);
            b.put("kick", &kick, a, n);
            b.put("snare", "backbeat", a, n);
            b.put(
                "hat",
                if peak {
                    "sixteenths"
                } else if s.part == ThemeA {
                    "offbeat"
                } else {
                    "eighths"
                },
                a,
                n,
            );
            rhythm::put_bass(b, p, s, "tri", a, n);
            let aa = if peak && (s.part == ThemeB || last) {
                a
            } else if peak {
                // 最高音が前半にあればそのブロックから
                p.peaks
                    .get(&a)
                    .map_or(a + half, |&c| (a + (c - a) / 8 * 8).min(a + half))
            } else {
                a + half
            };
            if peak || s.part == ThemeB {
                b.put("arp", k.arp, aa, e - aa);
            }
            // デューティ比をセクションで変える (A = 25%, B = 50%, A' = 12.5%, docs 5.6)
            let duty = match (s.part, peak) {
                (ThemeA, false) => 0.25,
                (ThemeB, false) => 0.5,
                (ThemeA, true) => 0.125,
                _ => 0.25,
            };
            b.hold("lead", "duty", a, duty);
            // PWM のリードは揺れの深さもセクションで変える (最初の主題 A は浅く、副主題・山で深く)
            if let Some(i) = b.lfo_pw_route("lead") {
                let depth = match (s.part, peak) {
                    (ThemeA, false) => 0.05,
                    (ThemeB, false) => 0.12,
                    _ => 0.18,
                };
                b.hold("lead", &format!("mods.{i}.depth"), a, depth);
            }
            if peak {
                climax_block(b, p, s);
            }
            fills(b, s, next, rng, 0.6);
        }
        // 歌もの型の B メロ (docs/genres/chiptune.md 13.3): ビートを保ち、後半でハットを 16 分・アルペジオを足し、最後の小節を
        // スネアのフィルにしてサビへ上がる
        Bridge if s.tpl.is_some_and(|t| t.has(form::Trick::PreChorus)) => {
            let kick = chip_kick(b, p);
            b.put("kick", &kick, a, n);
            b.put("snare", "backbeat", a, n - 1);
            b.put("snare", "fill_bar", e - 1, 1);
            b.put("hat", "eighths", a, half);
            b.put("hat", "sixteenths", a + half, n - half);
            rhythm::put_bass(b, p, s, "tri", a, n);
            b.put("arp", k.arp, a + half, n - half);
        }
        Bridge => {
            // ハーフタイムのドラム + アルペジオ (docs 5.8)
            b.put("kick", "downbeat", a, n);
            b.put("snare", "on3", a, n);
            b.put("tri", "tri_half", a, n);
            b.put("arp", k.arp, a, n);
            b.put("snare", "fill_bar", e - 1, 1);
        }
        Outro => ending::chip_outro(b, p, s),
        _ => unreachable!(),
    }
}

/// チップの主題のキックの型 (曲ごとに 1 つ。専用の乱数の系列 `chip-kick`。docs/genres/chiptune.md 13.2): 4 つ打ち・
/// 1・3 拍 (ロック / ポップ。スネアの 2・4 拍と交互)・8 ビート (1・3 拍 + 3 拍の裏)
fn chip_kick(b: &mut Builder, p: &Plan) -> String {
    match *Rng::new(p.seed, "chip-kick").weighted(&[(0, 0.4), (1, 0.35), (2, 0.25)]) {
        0 => "four".into(),
        1 => b.notes("chip_kick13", "x . x ."),
        _ => b.notes("chip_kick8", "x:8 . . . x x . ."),
    }
}

/// スネアロールの clip (4 分 → 8 分 → 16 分 → 32 分、最後の 1 拍は休符)
fn roll(b: &mut Builder, bars: u32) -> String {
    let name = format!("roll{bars}");
    if b.clips.contains_key(&name) {
        return name;
    }
    let q = (bars / 4).max(1) as usize; // 各段の小節数
    let mut s = String::new();
    for (i, (v, per_bar)) in [("4", 4), ("8", 8), ("16", 16), ("32", 32)]
        .iter()
        .enumerate()
    {
        let nb = if i == 3 { bars as usize - 3 * q } else { q };
        for bar in 0..nb {
            let last_bar = i == 3 && bar == nb - 1;
            let count = if last_bar { per_bar * 3 / 4 } else { *per_bar };
            s.push_str(&format!("x:{v}"));
            s.push_str(&" x".repeat(count - 1));
            if last_bar {
                s.push_str(" .:4");
            }
            s.push_str(" | ");
        }
    }
    let s = s.trim_end_matches(" | ").to_string();
    b.notes(&name, &s)
}

/// ライザー (ノイズのスイープ。長さはノートの音長。最後の 1 拍は空ける)
pub fn riser(b: &mut Builder, bars: u32) -> String {
    b.notes(&format!("riser{bars}"), &format!("x:{}b", bars * 4 - 1))
}
