//! future-bass から上げた部品 (ハーフタイムとハットのロール)。使うジャンル: future-bass・trap

use crate::compose::{Builder, Part, Plan, Rng};

/// ハーフタイムのハットの基本 (8 分、裏を弱く / 2・4 拍目の裏に 16 分。曲ごとに 1 つ) と、2 小節目に入れるロール (1 小節。3 連・32 分・付点を混ぜる)。
/// trap も借りる ([`hat_rolls`])
pub const HAT_BASES: &[(&str, &str)] = &[
    ("fb_hat", "x:8 x@60 x x@60 x x@60 x x@60"),
    // 2・4 拍目の裏に 16 分を足す
    (
        "fb_hat_skip",
        "x:16 . x@60 . x . x@60 x@50 x . x@60 . x . x@60 x@50",
    ),
];

pub const HAT_ROLLS: &[(&str, &str)] = &[
    // 最後の拍を 16 分 3 連
    (
        "roll_t16",
        "x:8 x@60 x x@60 x x@60 x:16t@70 x@60 x@75 x@65 x@85 x@95",
    ),
    // 最後の拍を 32 分
    (
        "roll_32",
        "x:8 x@60 x x@60 x x@60 x:32@60 x@65 x@70 x@75 x@80 x@85 x@90 x@100",
    ),
    // 2 拍目を 16 分 3 連、4 拍目を 32 分 (トラップ風)
    (
        "roll_mix",
        "x:8 x@60 x:16t@70 x@60 x@70 x@60 x@75 x@85 x:8 x@60 x:32@60 x@65 x@70 x@75 x@80 x@85 x@90 x@100",
    ),
    // 3 拍目の裏から 16 分
    (
        "roll_16",
        "x:8 x@60 x x@60 x x:16@65 x@75 x@85 x@70 x@80 x@95",
    ),
];

/// 4 つ打ちのまま残すセクション以外の 1 小節のキック `four` をハーフタイムのキック (`kicks` から曲ごとに 1 つ)、
/// バックビート (clap・snare) を 3 拍目だけ `on3`、裏のオープンハット `offbeat` を 4 拍目の裏だけ (`dub_ohat`) にする
/// (ゴーストキックも同じ形)。ドロップ・ヴァース・ブレイク・落ちサビがハーフタイム (ユーザーの決定: future bass・trap は
/// ドロップとヴァースの両方)。4 つ打ちのまま残すのは、ビルドと、前後の曲と重ねて繋ぐセットアップ・イントロ・アウトロ
/// (`melodicdubstep::half_time` と同じ)。乱数は専用の系列 `label`
pub fn half_time(b: &mut Builder, p: &Plan, kicks: &[&str], label: &str) {
    let kick = *Rng::new(p.seed, label).pick(kicks);
    let keep = four_floor(p);
    let swaps = [
        ("kick", "four", kick),
        ("kick_sc", "four", kick),
        ("clap", "backbeat", "on3"),
        ("snare", "backbeat", "on3"),
        ("ohat", "offbeat", "dub_ohat"),
    ];
    for (track, from, to) in swaps {
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) else {
            continue;
        };
        for pl in t.clips.iter_mut() {
            if pl.param.is_none()
                && pl.clip == from
                && !keep.iter().any(|&(a, e)| (a..e).contains(&pl.at.bar))
            {
                pl.clip = to.into();
            }
        }
    }
}

/// ハーフタイムの区間のハット (16 分・8 分・裏) を [`HAT_BASES`] の 1 つにし、セクションの 2・4 小節目… (偶数番目の小節) に
/// 確率 `p_roll` でロール ([`HAT_ROLLS`] から 1 小節ごとに引く) を入れる。展開直前のリズム変化 (キックの `acc_*`)・キメ・
/// セクションの最後の小節 (フィル) には置かない。`b.notes` の登録もここでする。乱数は専用の系列 `label`
pub fn hat_rolls(b: &mut Builder, p: &Plan, p_roll: f64, label: &str) {
    hat_rolls_from(b, p, p_roll, label, HAT_BASES, HAT_ROLLS);
}

/// [`hat_rolls`] の基本とロールの表を差し替えた版 (future-bass は休符の多い [`FB_HATS`]・[`FB_HAT_ROLLS`])
pub fn hat_rolls_from(
    b: &mut Builder,
    p: &Plan,
    p_roll: f64,
    label: &str,
    bases: &[(&str, &str)],
    rolls: &[(&str, &str)],
) {
    let mut rng = Rng::new(p.seed, label);
    let base = rng.pick(bases).0;
    for &(name, text) in bases.iter().chain(rolls) {
        b.notes(name, text);
    }
    let keep = four_floor(p);
    let skip: Vec<u32> = b
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|c| c.clip.starts_with("acc_"))
        .map(|c| c.at.bar)
        .collect();
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "hat") else {
        return;
    };
    for pl in t.clips.iter_mut() {
        if pl.param.is_none()
            && matches!(pl.clip.as_str(), "sixteenths" | "eighths" | "offbeat")
            && !keep.iter().any(|&(a, e)| (a..e).contains(&pl.at.bar))
        {
            pl.clip = base.into();
        }
    }
    for s in p.secs.iter().filter(|s| !four_floor_part(s.part)) {
        for bar in (s.at + 1..s.end() - 1).step_by(2) {
            if skip.contains(&bar) || p.kime == Some(bar) || !rng.chance(p_roll) {
                continue;
            }
            let roll = rng.pick(rolls).0;
            b.replace_bar("hat", bar, roll, &[base]);
        }
    }
}

pub fn four_floor_part(part: Part) -> bool {
    matches!(
        part,
        Part::Build | Part::BMelo | Part::Setup | Part::Intro | Part::Outro
    )
}

/// 4 つ打ちのまま残すセクション (ビルドと、前後の曲と重ねるセットアップ・イントロ・アウトロ) の (開始, 終了) 小節。
/// セットアップを続く行に合わせるジャンル (`GenreDef::setup_follow`) はビルドだけ (セットアップ・イントロ・アウトロの
/// 行の `plays` で残した役もハーフタイムに。ロールを置く小節 ([`four_floor_part`]) は変えない)
fn four_floor(p: &Plan) -> Vec<(u32, u32)> {
    let edge =
        |x: Part| p.genre.setup_follow && matches!(x, Part::Setup | Part::Intro | Part::Outro);
    p.secs
        .iter()
        .filter(|s| four_floor_part(s.part) && !edge(s.part))
        .map(|s| (s.at, s.end()))
        .collect()
}
