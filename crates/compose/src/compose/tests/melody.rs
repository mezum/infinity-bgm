//! メロディ・リズム・ベースの回帰テスト

use super::common::*;
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{Draft, SectionKind};
use std::collections::{BTreeMap, BTreeSet};

/// メロディの品質指標 (docs/genres.md 7.4 と docs/melody.md 5 章の目安)
#[test]
fn melody_quality() {
    let mut bad = vec![];
    for g in heavy_genres() {
        // 主題がフック寄りのジャンル (docs/genre_character.md 5.5 の段 ②): 1〜2 小節の同じ音型を繰り返し、頭か休符から入る
        let hook = matches!(
            g,
            Genre::PeakTime
                | Genre::Psytrance
                | Genre::Bigroom
                | Genre::PianoHouse
                | Genre::DeepHouse
                | Genre::Rawstyle
        );
        // 音程の分布はフック (1 つのモチーフの反復) の型で曲ごとに大きく振れるので、
        // 1 曲ごとには外れ値だけを弾き、目安の範囲はジャンル内の平均で確かめる
        let mut sum = [0.0; 5];
        // アウフタクト: [セクション頭の割合, それ以外の 4 小節頭の割合, モチーフ単位の割合, 1 曲の回数,
        // サビ相当の頭の割合]
        let mut pickup = [0.0; 5];
        // 動きの型 (docs/melody.md 6.16) を曲ごとに選ぶので、ジャンル平均は 5 曲では振れが大きい。20 曲で見る
        let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..115).collect();
        // ドロップのリフを主役とするジャンル (`RIFF_LEAD`。主旋律のある曲が 3〜4 割) は、主旋律のある曲が 20 曲の半分になるまで seed を足す
        let base = seeds.len();
        let seeds = riff_lead_seeds(g, seeds);
        let (mut no_climax_songs, mut main) = (0, 0);
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            let m = analyze(&s);
            let id = format!("{g:?} seed {seed}: {m}");
            // 雛形から作った曲で、選ばれた雛形に主旋律を鳴らすビルドの行が無い (ビルドが無いか、`plays` が主旋律を抜く。
            // gabber の型 1 のキック・ロールのビルド。docs/genres/gabber.md 14 章)
            let no_build = {
                let p = plan_for(g.def(), seed, &Options::default());
                p.secs.iter().any(|x| x.tpl.is_some())
                    && (0..p.secs.len())
                        .all(|i| p.secs[i].part != Build || tpl_cuts(&p, i, form::Role::Lead))
            };
            let iv = m.intervals;
            // 1 曲ごとの外れ値の検査は `SEEDS` の 5 曲 (追加の 15 曲は平均だけ)
            let each = SEEDS.contains(&seed);
            // ドロップに主旋律の無い曲 (`ANTI_END`。下の `no_climax`) は弱起の平均に入れない (主旋律がビルド・ブレイクの断片だけ)
            let no_climax =
                ANTI_END.contains(&g) && !lead_drops(&s).contains(&true) || riff_only(g, &s);
            // 雛形で主旋律を鳴らさない曲 (`tpl_no_lead`) は、主旋律がイントロ・アウトロの断片だけなので、1 曲ごとの音程・
            // リズムの検査と音数を見ない (音域だけ見る。型 2 はスタブのリフも鳴らさない)
            let fragments = tpl_no_lead(g, seed);
            for (a, x) in pickup.iter_mut().zip([
                m.entry_pickup_ratio,
                m.inner_pickup_ratio,
                m.pickup_motif_ratio,
                m.pickup_count as f64,
                m.main_entry_pickup_ratio,
            ]) {
                *a += if no_climax { 0.0 } else { x };
            }
            // アウフタクトが導く先は必ず小節の 1 拍目
            if m.pickup_off_downbeat > 0 {
                bad.push(format!("{g:?} {seed}: 1 拍目以外へのアウフタクト"));
            }
            // アウフタクトが前の音と重ならない (同じトラックで前の音を切ってから入る)
            for &name in MELODY_TRACKS {
                let ev = stats::expand(&s, name);
                for w in ev.windows(2) {
                    if w[0].beat + w[0].dur > w[1].beat + 1e-9 {
                        bad.push(format!(
                            "{g:?} {seed}: {name} の音が重なる ({} 拍)",
                            w[1].beat
                        ));
                    }
                }
            }
            // リフが主役の曲 (`riff_only`) と雛形で主旋律を鳴らさない曲 (`fragments`) の旋律は断片だけなので、音程の平均に入れない
            if !riff_only(g, &s) && !fragments {
                main += 1;
                for (a, x) in sum.iter_mut().zip(iv) {
                    *a += x;
                }
            }
            // テクノ・サイケデリックトランスは 1〜2 コードの停滞の上で短いモチーフを反復する様式 (docs/genres.md
            // 「テクノ」「サイケデリックトランス」) なので、同じリズムの割合を 1 割ほど広く見る。主題をフック寄り
            // (同じ音のままの反復・リズムフェイク。docs/genre_character.md 5.5 の段 ②) にしたジャンルも同じ。
            // フックは 1 つのモチーフが主題の 4 分の 3 を占めるので、同音・2 度・音階の連続の割合はそのモチーフ 1 つで
            // 決まる (連打のスタブ、分散和音のフック、4 音の音階のフック)。乱高下・音階だけの曲を弾く目安として広めに見る
            let (same_hi, rhythm_hi) = if hook { (0.5, 0.6) } else { (0.35, 0.5) };
            // 雛形の宣言で、ドロップ・ビルド・イントロ・アウトロ以外の行 (ヴァース・ブレイク) がどれも主旋律を抜く曲 (trap の型 1 の
            // ブレイク (ヴァース)・型 2 のベース抜きのブレイク。docs/genres/trap.md 14・15 章) は、旋律がドロップのフックとビルドの
            // 断片だけになり、同音の割合はフックで決まる。同音だけフック寄りと同じ 0.5 まで見る
            let hook_only = {
                let p = plan_for(g.def(), seed, &Options::default());
                let mid: Vec<usize> = (0..p.secs.len())
                    .filter(|&i| {
                        p.secs[i].tpl.is_some()
                            && !matches!(p.secs[i].part, Drop | Build | Intro | Outro)
                    })
                    .collect();
                !mid.is_empty() && mid.iter().all(|&i| tpl_cuts(&p, i, form::Role::Lead))
            };
            let same_hi = if hook_only { 0.5 } else { same_hi };
            // euphoric の 1 回目のドロップがアンチクライマックス (主旋律なし) の曲は、主旋律が最後のクライマックスの反復に偏るので
            // 最頻リズムをフック寄りと同じ 0.6 まで見る (docs/genres/euphoric.md 11.5。seed 2 で 0.52)
            let rhythm_hi = if g == Genre::Euphoric && lead_drops(&s).contains(&false) {
                0.6
            } else {
                rhythm_hi
            };
            // フック寄りの 2 度の下限は 0.05 (6.20 で 0.04 に下げたのを、経過音で繋ぐ決まり (docs/melody.md 6.21) で戻した)
            // 音階の連続 (同じ向きの 2 度が 4 つ以上) は、慣性の規則 (2 度で動いたら同じ向きへ続ける。docs/melody.md 6.21) で
            // 5 音の音階の断片が増えるので 0.15 → 0.25 (経過音で繋ぐ処理は 5 つ目の同じ向きの 2 度に減点する)
            let (step_lo, run_hi) = if hook { (0.05, 0.35) } else { (0.1, 0.25) };
            // 漸進型 (form.rs の `progressive`) はビルド (順次で上がる vox のロングトーン) が最後の山の前の 1 回だけなので、
            // 2 度の割合は主題のフック (反復と跳躍) でほぼ決まる。下限はフック寄りと同じ 0.05 まで下げる
            // 主旋律を鳴らすビルドの無い雛形の曲 (`no_build`) も同じ (ビルドの順次で上がる線が無い)
            let step_lo = if g.def().form.shape == form::Shape::Progressive || no_build {
                f64::min(step_lo, 0.05)
            } else {
                step_lo
            };
            // グルーヴ型はビルド (vox のロングトーン) が無く、ヴァースに旋律を置かないので、旋律はほぼ主題とその変形だけ。
            // 順次で動く主題 (docs/melody.md 6.20) の曲は 2 度が 0.7 を少し超える (NuDisco seed 1 で 0.72)
            // 経過音をコードに縛らない決まり (docs/melody.md 6.21) で全体を +0.1 (16 分の線のリフで 0.73)。ほぼ音階だけの線は
            // 下の「音階の連続」で弾く
            let step_hi = if g.def().form.shape == form::Shape::Groove {
                0.85
            } else {
                0.8
            };
            // ドロップに主旋律の無い曲 (rawstyle のクライマックスなし・hard-techno の主題の無い曲。`lead_drops`) は、ドロップの主役
            // (rawstyle のスクリーチ・hard-techno のスタブのループ) を音数に数え、「ドロップが最も厚い」と主旋律のリズムの多様さから
            // 外す (ビルドの刻みのほうが密。半分まで)
            no_climax_songs += no_climax as usize;
            let screech = if no_climax {
                stats::expand(&s, "screech").len() + stats::expand(&s, "stab_loop").len()
            } else {
                0
            };
            // future-bass のボーカルチョップ風のリードは、作った旋律を音色として丸ごと 1 オクターブ上げて鳴らす (ユーザーの決定
            // 2026-12-30。docs/genres/future-bass.md 30 章)
            let raised = g == Genre::FutureBass
                && s.tracks.iter().any(|t| {
                    t.name == "lead"
                        && matches!(&t.inst, crate::score::Instrument::Synth(x)
                            if x.filter.mode == crate::synth::FilterMode::Formant)
                });
            let top = if raised { 108 } else { 96 };
            let checks = [
                ("音数", m.notes + screech > 60),
                // 強拍の倚音 (2 度上から解決する非和声音) を意図して入れるので 1 割強は許す。
                // テンション着地・共通音保持などの動きの型 (docs/melody.md 6.16) は強拍に構成音とぶつからない
                // テンションを置くので、コードトーンだけの率は 4 割まで下がってよい (テンションの多い曲で 0.46)
                // フック寄りのジャンルは、テンションを含むフックを進行の上で同じ音のまま繰り返すので 0.35 まで
                (
                    "強拍のコードトーン率",
                    m.strong_chord_tone >= if hook { 0.35 } else { 0.4 },
                ),
                ("強拍のコードトーン・テンション率", m.strong_stable >= 0.8),
                // 1 セクション内は 2 オクターブ (ユーロビートのリフ) まで
                ("セクション内の音域", m.section_range <= 24),
                ("音域", m.highest <= top && m.lowest >= 52),
                ("同音連続", m.max_same_run <= 4),
                ("同音の割合", iv[0] <= same_hi),
                // 順次がほぼ無い乱高下と、ほぼ順次だけの曲を弾く。音数の少ないフック (3 3 5 4 3 / 4 3 2 など) は
                // 2 度が 6 割を超えても自然なので、なだらかさは下のジャンル平均で見る (旧実装は平均 0.62〜0.68)
                ("2 度の割合", (step_lo..=step_hi).contains(&iv[1])),
                ("6 度以上の割合", iv[4] <= 0.25),
                (
                    "音階の連続",
                    m.max_scale_run <= 8 && m.scale_run_ratio <= run_hi,
                ),
                // 跳躍が 2〜3 回しか無い曲もあるので、1 曲ごとには緩めにする
                // peak time techno は跳躍の後に同じ音を連打する型 (オクターブ上の連打のスタブ) があるので見ない。
                // 他のフック寄りのジャンルは、跳躍のあとの順次 (docs/melody.md 6.20) を入れてから見る
                (
                    "跳躍後の反行率",
                    g == Genre::PeakTime || m.leap_recovery >= 0.5,
                ),
                // 雛形にビルドの無い曲 (psytrance の型 2。docs/genres/psytrance.md 4.4) はビルドのロングトーンが無いので 2 種から
                ("音価の種類", m.dur_kinds >= if no_build { 2 } else { 5 }),
                ("最頻リズムの割合", m.top_rhythm_share <= rhythm_hi),
                // フック寄りのジャンルは 1〜2 小節のリズムとそのリズムフェイクで組むので 4 種から。主旋律を鳴らすビルドの
                // 無い雛形の曲 (`no_build`。detroit-techno・prog-house の型 2) もビルドのロール・ロングトーンの分が無いので 4 種から
                (
                    "リズムの種類",
                    m.distinct_rhythms >= if hook || no_build { 4 } else { 5 },
                ),
            ];
            // 主旋律が無い曲はビルド・ブレイクの短い旋律だけなので、主旋律のリズムの多様さ (音価・リズムの種類) は見ない
            let rhythm = ["音価の種類", "最頻リズムの割合", "リズムの種類"];
            for (what, ok) in checks {
                let skip = no_climax && rhythm.contains(&what) || fragments && what != "音域";
                if each && !ok && !skip {
                    bad.push(format!("{what}: {id}"));
                }
            }
            // ドロップ (サビ) が最も厚い
            let max_drop = m
                .density
                .iter()
                .filter(|d| d.0 == SectionKind::Drop)
                .map(|d| d.2)
                .fold(0.0, f64::max);
            for d in m.density.iter().filter(|_| !no_climax) {
                assert!(d.2 <= max_drop, "{id}");
            }
            let brk = m.density.iter().filter(|d| d.0 == SectionKind::Break);
            for d in brk {
                assert!(d.2 < max_drop * 0.6, "{id}");
            }
        }
        assert!(
            (seeds.len() - no_climax_songs) * 2 >= base,
            "{g:?}: 外した曲 {no_climax_songs}"
        );
        for a in &mut sum {
            *a /= main as f64;
        }
        for a in &mut pickup {
            *a /= (seeds.len() - no_climax_songs) as f64;
        }
        // ジャンル平均の目安 (docs/melody.md 5 章)。歌曲コーパスは同音 20% / 2 度 49% / 3 度 16% /
        // 4〜5 度 11% / 6 度以上 4%。器楽は声楽より同音が少なくオクターブが多い (docs/melody.md 1 章) ので、
        // 同音は下限を下げ、跳躍側に寄せた範囲にしている
        // フック寄りのジャンルは主題を頭か休符から入る (弱起を付けない) ので、弱起の割合の下限を見ない
        let inner_hi = if g.def().theme.breath.is_empty() {
            0.2
        } else {
            0.25
        };
        println!("{g:?}: 弱起 {pickup:.2?}");
        let pick_lo = |x: f64| if hook { 0.0 } else { x };
        let avg = [
            ("同音", sum[0], 0.06, 0.3),
            // アウフタクト (多くは順次) を減らし、説明できない非和声音 (2 度で動く浮いた音) をコードトーンへ
            // 直した (tidy) ので、2 度の下限と跳躍の上限を広げた (0.3 → 0.25、0.3 → 0.33)。big room が 0.25〜0.29 になる
            // 経過音をコードに縛らず、跳躍のあとを 2 度で受ける (docs/melody.md 6.21) ので、歌える線のジャンルは 2 度が
            // 5 割を超える (主題の目標が 5 割以上)。上限 0.52 → 0.62、跳躍の下限 0.1 → 0.08 (分散和音の 3 度・4 度の往復が
            // 経過音に置き換わる。16 分のリフの psytrance で 0.09)。フック寄りの 2 度の下限は 0.23 (休符で区切ったスタブの
            // peak time techno は経過音で繋げる所が少なく、変更前から 0.25 前後)
            ("2 度", sum[1], if hook { 0.23 } else { 0.25 }, 0.62),
            ("4 度以上", sum[3] + sum[4], 0.08, 0.33),
            ("6 度以上", sum[4], 0.0, 0.15),
            // アウフタクトは構造上の強い頭だけ: セクションの入りの半分前後、それ以外の 4 小節頭とモチーフ単位は
            // まれ、1 曲に数回〜十数回 (docs/melody.md 6.2。前回は 4 小節頭の 4〜8 割に付けていて使いすぎだった)
            // セクション頭全体には B メロ相当 (弱起を付けない) も入る
            ("セクション頭の弱起", pickup[0], pick_lo(0.15), 0.8),
            // 上限は「毎回は付けない」。歌もの型の jcore (弱起の確率 0.7) は 5 曲のくじで 0.9 を少し超えることがある
            // (経過音をコードに縛らない決まり、docs/melody.md 6.21 で主の乱数の進み方が変わって 0.90 → 0.9 超え) ので 0.95
            ("サビ相当の頭の弱起", pickup[4], pick_lo(0.3), 0.95),
            ("それ以外の 4 小節頭の弱起", pickup[1], 0.0, 0.2),
            // 息継ぎを区切りからずらすジャンルは、弱起の型の曲 (4 割) が 2 小節ごとに付ける (docs/melody.md 6.29)
            ("モチーフ単位の弱起", pickup[2], 0.0, inner_hi),
            ("1 曲の弱起の回数", pickup[3], pick_lo(1.0), 15.0),
        ];
        for (what, x, lo, hi) in avg {
            if !(lo..=hi).contains(&x) {
                bad.push(format!(
                    "{g:?} 平均の{what}の割合 {x:.2} が {lo}〜{hi} の外"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// シードが違えばメロディが十分に違う (リズム位置と音程の 3-gram の Jaccard 係数)
#[test]
fn seeds_differ() {
    for g in heavy_genres() {
        // 雛形で主旋律を鳴らさない曲 (`tpl_no_lead`) は比べない (主題が無い)
        let seeds: Vec<u64> = SEEDS
            .iter()
            .copied()
            .filter(|&x| !tpl_no_lead(g, x))
            .collect();
        let sigs: Vec<BTreeSet<[(i32, i32); 3]>> = seeds
            .iter()
            .map(|&seed| {
                let sig = stats::signature(&melody_view(g, generate(g, seed, &Options::default())));
                sig.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
            })
            .collect();
        for i in 0..sigs.len() {
            for j in i + 1..sigs.len() {
                let inter = sigs[i].intersection(&sigs[j]).count() as f64;
                let union = sigs[i].union(&sigs[j]).count() as f64;
                assert!(
                    inter / union < 0.3,
                    "{g:?}: seed {} と {} が似すぎ ({:.2})",
                    seeds[i],
                    seeds[j],
                    inter / union
                );
            }
        }
    }
}

/// 展開・ループの直前のリズム変化 (rhythm::accents): 4 つ打ちのセクションの最後の小節のうち 2〜7 割でキックが
/// 変化し (ジャンルごとに 15% 以上)、種類が 4 種以上、コード楽器も同じリズムになる曲があり、ゴーストキック
/// (サイドチェインの検出元) にも同じ変化が写る。全部の展開で変える曲ばかりにはならない
#[test]
fn rhythm_accents() {
    let mut kinds = BTreeSet::new();
    let (mut ends, mut varied, mut chord_songs, mut all_varied) = (0, 0, 0, 0);
    let mut by_genre = vec![];
    for g in heavy_genres() {
        let (mut ge, mut gv) = (0, 0);
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let find = |n: &str| s.tracks.iter().find(|t| t.name == n);
            let acc: BTreeMap<u32, &str> = find("kick")
                .unwrap()
                .clips
                .iter()
                .filter(|c| c.clip.starts_with("acc_"))
                .map(|c| (c.at.bar, c.clip.as_str()))
                .collect();
            kinds.extend(acc.values().map(|c| c.to_string()));
            if let Some(sc) = find("kick_sc") {
                for (bar, c) in &acc {
                    assert!(
                        sc.clips.iter().any(|x| x.at.bar == *bar && x.clip == *c),
                        "{g:?} {seed}: ゴーストキックに {c} が無い ({bar} 小節)"
                    );
                }
            }
            chord_songs += find("chords")
                .is_some_and(|t| t.clips.iter().any(|c| c.clip.starts_with("acc_")))
                as usize;
            let (mut e, mut v) = (0, 0);
            for w in s.sections.windows(2) {
                let four = matches!(w[0].kind, SectionKind::Verse | SectionKind::Drop)
                    && !w[0].name.starts_with("quiet");
                if four && w[1].kind != SectionKind::Outro {
                    e += 1;
                    v += acc.contains_key(&(w[0].at + w[0].bars - 1)) as usize;
                }
            }
            all_varied += (e > 1 && v == e) as usize;
            ge += e;
            gv += v;
        }
        by_genre.push((g, gv as f64 / ge as f64));
        ends += ge;
        varied += gv;
    }
    let rate = varied as f64 / ends as f64;
    let songs = heavy_genres().len() * 20;
    println!(
        "展開の直前のリズム変化 {rate:.2} {by_genre:?} 種類 {kinds:?} コードも変わる曲 {chord_songs}/{songs}、全部の展開で変える曲 {all_varied}"
    );
    assert!(by_genre.iter().all(|x| x.1 >= 0.15), "{by_genre:?}");
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!((0.2..=0.7).contains(&rate), "{rate}");
        assert!(kinds.len() >= 4, "{kinds:?}");
        assert!(chord_songs * 5 >= songs, "{chord_songs}");
        assert!(all_varied * 4 <= songs, "{all_varied}");
    }
}

/// A メロ相当とサビ相当の間 (ビルド・B メロ・ブリッジ) にメロディがあり、音価の中央値がサビ相当より長く、
/// 前のメロディのあるセクション (A 相当) 以上 (シンプルなタイミング)。最後の音はサビの最初の音より低い (サビへ上がる導線)
#[test]
fn pre_chorus_melody() {
    let mut bad = vec![];
    for g in heavy_genres() {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let p = plan_for(g.def(), seed, &Options::default());
            let mut ev: Vec<stats::Ev> = MELODY_TRACKS
                .iter()
                .flat_map(|t| stats::expand(&s, t))
                .collect();
            ev.sort_by(|a, b| a.beat.total_cmp(&b.beat));
            let in_sec = |sec: &crate::score::Section| -> Vec<stats::Ev> {
                let (a, b) = (
                    (sec.at - 1) as f64 * 4.0,
                    (sec.at + sec.bars - 1) as f64 * 4.0,
                );
                ev.iter()
                    .filter(|e| e.beat >= a && e.beat < b)
                    .copied()
                    .collect()
            };
            let median = |v: &[stats::Ev]| {
                let mut d: Vec<f64> = v.iter().map(|e| e.dur).collect();
                d.sort_by(f64::total_cmp);
                d[d.len() / 2]
            };
            for (i, sec) in s.sections.iter().enumerate() {
                let b_like = ["build", "B melo", "bridge"]
                    .iter()
                    .any(|n| sec.name.starts_with(n));
                // 雛形の行が主旋律を抜くビルド (gabber のキック・ロール) は見ない
                if !b_like || tpl_cuts(&p, i, form::Role::Lead) {
                    continue;
                }
                let id = format!("{g:?} {seed} {}", sec.name);
                let v = in_sec(sec);
                if v.len() < 4 {
                    bad.push(format!("{id}: メロディが {} 音", v.len()));
                    continue;
                }
                let m = median(&v);
                println!("{g:?} {seed} {}: {} 音, 中央値 {m} 拍", sec.name, v.len());
                // ユーロビートの B メロは伸ばさず刻む (docs/genres/eurobeat.md 15 章。長さは `eurobeat_verse_riff`、サビより
                // 打が少ないことは `eurobeat_chorus_chops`)
                if g == Genre::Eurobeat && sec.name.starts_with("B melo") {
                    continue;
                }
                // 前後でメロディのあるセクション
                let around = [
                    s.sections[..i].iter().rev().find(|x| in_sec(x).len() >= 4),
                    s.sections.get(i + 1),
                ];
                for x in around.into_iter().flatten() {
                    let w = in_sec(x);
                    if w.len() >= 4 {
                        println!("    {}: 中央値 {} 拍", x.name, median(&w));
                    }
                    // サビ相当より長く、A 相当 (big room のハーフタイムのヴァースなど) より短くはない
                    let after = x.at > sec.at;
                    if w.len() >= 4 && (median(&w) > m || (after && median(&w) >= m)) {
                        bad.push(format!(
                            "{id}: 音価の中央値 {m} 拍が {} ({} 拍) 以下",
                            x.name,
                            median(&w)
                        ));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 一時転調から戻る (と行く) ビルドのロール: 転調のセクションへの弱起は消す (`emit_melody`) が、消える弱起が前の
/// フレーズの末尾を削って直前の 2 小節の主旋律が消え、作曲時には有ったその主旋律からロールを作っていた
/// (シンセウェーブの追加中の seed 12 の break 1 → build 2 (key +3 home)。今の作曲では house 3198・trance 1553 など)。
/// 全ジャンルの 300 曲と修正前に食い違った曲で、直前の 2 小節の主旋律の有無とロールの有無が一致する
#[test]
fn build_roll_after_away_return() {
    use crate::compose::internals::harmony::ModKind;
    let (mut n, mut bad) = (0, vec![]);
    // 修正前に食い違った曲 (5000 seed の走査で見つけたもの) + 全ジャンルの 300 曲
    let known = [
        (Genre::Synthwave, 962),
        (Genre::Synthwave, 1196),
        (Genre::PianoHouse, 3198),
        (Genre::Uplifting, 1553),
        (Genre::Uplifting, 2824),
    ];
    let songs = GENRES
        .into_iter()
        .flat_map(|g| (1..=300).map(move |s| (g, s)))
        .chain(known);
    {
        for (g, seed) in songs {
            let p = plan_for(g.def(), seed, &Options::default());
            let ats: Vec<u32> = p
                .mods
                .iter()
                .filter(|x| x.kind != ModKind::Lift)
                .map(|x| x.bar)
                .collect();
            if ats.is_empty() {
                continue;
            }
            let s = generate(g, seed, &Options::default());
            for sec in s.sections.iter().filter(|x| ats.contains(&x.at)) {
                if !sec.name.starts_with("build")
                    || matches!(g, Genre::PeakTime | Genre::MelodicDubstep)
                {
                    continue;
                }
                n += 1;
                let (a, e) = (
                    (sec.at - 1) as f64 * 4.0,
                    (sec.at + sec.bars - 1) as f64 * 4.0,
                );
                let roll = ["lead", "keys", "keys_pno"]
                    .iter()
                    .flat_map(|t| stats::expand_roll(&s, t))
                    .any(|x| x.beat >= a - 1e-6 && x.beat < e);
                let melody = ["lead", "keys", "keys_pno"]
                    .iter()
                    .flat_map(|t| stats::expand(&s, t))
                    .any(|x| x.beat >= a - 8.0 - 1e-6 && x.beat < a);
                if melody != roll {
                    bad.push(format!(
                        "{g:?} {seed} {}: 直前の主旋律 {melody}・ロール {roll}",
                        sec.name
                    ));
                }
            }
        }
    }
    println!("一時転調のビルド {n}");
    assert!(n >= 20, "{n}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ビルドのメロディのロール (docs/melody.md 6.9): 直前のセクションの最後の 2 小節に主旋律 (lead / keys) があるビルドには、
/// 同じトラックでその断片のロールがあり、無いビルドには無い (ユーロビート・チップチューンはビルドが無いので無し、
/// テクノは対象外)。
/// ロールの音はコードトーン (スケール内)、最後の 1 拍は空き、繰り返しの間隔は後ろほど短く (最後の 2 小節は半拍以下)、
/// 最後は 32 分まで詰まり、32 分は空ける最後の 1 拍の直前の 2 拍だけ、強さはビルドの頭から終わりへ上がる
#[test]
fn build_roll() {
    use crate::score::Token;
    let mut bad = vec![];
    let mut rates = vec![];
    for g in heavy_genres() {
        let (mut builds, mut rolled, mut songs, mut thirty2) = (0, 0, 0, 0);
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let p = plan_for(g.def(), seed, &Options::default());
            let id = format!("{g:?} {seed}");
            let mut any = false;
            for (i, sec) in s.sections.iter().enumerate() {
                let (a, e) = (
                    (sec.at - 1) as f64 * 4.0,
                    (sec.at + sec.bars - 1) as f64 * 4.0,
                );
                let roll: Vec<stats::Ev> = ["lead", "keys", "keys_pno"]
                    .iter()
                    .flat_map(|t| stats::expand_roll(&s, t))
                    .filter(|x| x.beat >= a - 1e-6 && x.beat < e)
                    .collect();
                if !sec.name.starts_with("build") {
                    if !roll.is_empty() {
                        bad.push(format!("{id} {}: ビルドの外にロール", sec.name));
                    }
                    continue;
                }
                builds += 1;
                let prev = &s.sections[i - 1];
                // テクノ・ダブステップはビルドにメロディを置かない様式なので対象外 (ロールが無いことを確かめる)
                // synthwave のサックスのソロ (`sax`) は、ブレイクの鍵盤の主題を移したもの (ロールはその主題から作る)
                // 雛形の行が主旋律を抜くビルド (gabber のキック・ロール) も同じ
                let melody = !matches!(g, Genre::PeakTime | Genre::MelodicDubstep)
                    && !tpl_cuts(&p, i, form::Role::Lead)
                    && ["lead", "keys", "keys_pno", "sax"]
                        .iter()
                        .flat_map(|t| stats::expand(&s, t))
                        .any(|x| {
                            x.beat >= a - 8.0 - 1e-6
                                && x.beat < a
                                && prev.kind != SectionKind::Setup
                        });
                if melody != !roll.is_empty() {
                    bad.push(format!(
                        "{id} {}: 直前の主旋律 {melody}・ロール {}",
                        sec.name,
                        roll.len()
                    ));
                    continue;
                }
                if roll.is_empty() {
                    continue;
                }
                rolled += 1;
                any = true;
                let mut roll = roll;
                roll.sort_by(|x, y| x.beat.total_cmp(&y.beat));
                for x in &roll {
                    if x.mask >> x.midi.rem_euclid(12) & 1 == 0 {
                        bad.push(format!(
                            "{id} {} 拍 {}: コードトーンでない",
                            sec.name, x.beat
                        ));
                    }
                    if x.beat + x.dur > e - 1.0 + 1e-6 {
                        bad.push(format!(
                            "{id} {} 拍 {}: 最後の 1 拍に掛かる",
                            sec.name, x.beat
                        ));
                    }
                }
                // 繰り返しの間隔: ロールの区間 (最後の 8 小節) の最初の 2 小節と最後の 2 小節の発音間隔の中央値
                let ioi = |from: f64, to: f64| {
                    let b: Vec<f64> = roll
                        .iter()
                        .map(|x| x.beat)
                        .filter(|&x| x >= from && x < to)
                        .collect();
                    let mut d: Vec<f64> = b.windows(2).map(|w| w[1] - w[0]).collect();
                    d.sort_by(f64::total_cmp);
                    d.get(d.len() / 2).copied()
                };
                // (4 小節のビルド (雛形の宣言) はロールの区間が 4 小節)
                let rb = (sec.bars.min(8) * 4) as f64;
                let (first, last) = (ioi(e - rb, e - rb + 8.0), ioi(e - 8.0, e));
                if !matches!((first, last), (Some(f), Some(l)) if l <= 0.5 + 1e-6 && l <= f) {
                    bad.push(format!("{id} {}: 間隔 {first:?} → {last:?}", sec.name));
                }
                // 最後は 32 分まで細かくなる: 最後の小節 (最後の 1 拍は空き) の発音間隔の最小が 32 分
                // (転調の準備の和音の上で休むビルドは最後の小節が空のことがあるので、割合で見る)
                let tail: Vec<f64> = roll
                    .iter()
                    .map(|x| x.beat)
                    .filter(|&x| x >= e - 4.0 - 1e-6)
                    .collect();
                let min = tail
                    .windows(2)
                    .map(|w| w[1] - w[0])
                    .fold(f64::MAX, f64::min);
                thirty2 += ((min - 0.125).abs() < 1e-6) as usize;
                if min < 0.125 - 1e-6 {
                    bad.push(format!("{id} {}: 32 分より細かい {min}", sec.name));
                }
                // 32 分は空ける最後の 1 拍の直前の 2 拍だけ (感想「32 分は最後の 2 拍だけにしたい」)
                if let Some(w) = roll
                    .windows(2)
                    .find(|w| w[1].beat - w[0].beat < 0.25 - 1e-6 && w[0].beat < e - 3.0 - 1e-6)
                {
                    bad.push(format!(
                        "{id} {} 拍 {}: 最後の 2 拍より前に 32 分",
                        sec.name, w[0].beat
                    ));
                }
            }
            // 強さ: ロールの clip ごとに上がっていき、最後は 100 以上
            for t in s
                .tracks
                .iter()
                .filter(|t| t.name == "lead" || t.name == "keys")
            {
                for pl in t.clips.iter().filter(|p| stats::is_roll(&p.clip)) {
                    let v: Vec<u8> = s.clips[&pl.clip]
                        .notes
                        .iter()
                        .flat_map(|n| &n.0)
                        .filter_map(|x| match x {
                            Token::Note { vel, .. } => *vel,
                            _ => None,
                        })
                        .collect();
                    if v.windows(2).any(|w| w[1] < w[0]) || v.is_empty() {
                        bad.push(format!("{id} {}: 強さ {v:?}", pl.clip));
                    }
                }
            }
            songs += any as usize;
        }
        println!(
            "{g:?}: ロールのあるビルド {rolled} / {builds}、曲 {songs} / 20、32 分まで {thirty2}"
        );
        if thirty2 * 10 < rolled * 8 {
            bad.push(format!(
                "{g:?}: 32 分まで細かくなるロール {thirty2} / {rolled}"
            ));
        }
        rates.push((g, rolled, builds));
    }
    // ハウス・トランス・big room のどれでも出る
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(rates.iter().filter(|r| r.1 > 0).count() >= 3, "{rates:?}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 経過音・刺繍音はコードに縛らない (docs/melody.md 6.21): I の上の G A B A G (8 分) の A・B・A は、前後のどちらかが
/// コードトーンでなくても前後と 2 度で繋がるので仕上げ (`tidy`) で動かない。同じ形の 2 分音符の非和声音は動く
#[test]
fn passing_tones_free() {
    use melody::{Figure, Note, Role};
    let h = Harm::new(crate::score::Scale::Major, &["1".to_string()]);
    let line = |len: i32| -> Vec<Note> {
        [4, 5, 6, 5, 4]
            .iter()
            .enumerate()
            .map(|(i, &step)| Note {
                start: i as i32 * len,
                len,
                step,
                acc: 0,
                role: Role::Passing,
                fig: Figure::Line,
            })
            .collect()
    };
    let mut v = line(2 * S16);
    melody::tidy(&h, &mut v);
    assert_eq!(
        v.iter().map(|n| n.step).collect::<Vec<_>>(),
        [4, 5, 6, 5, 4]
    );
    let mut v = line(8 * S16);
    melody::tidy(&h, &mut v);
    assert_ne!(
        v.iter().map(|n| n.step).collect::<Vec<_>>(),
        [4, 5, 6, 5, 4]
    );
}

/// メロディの音は「コードトーン + 経過音・刺繍音 (+ 意図した倚音・掛留)」で説明できる。説明できない浮いた音は
/// 1% 未満 (改善前は 5〜10%)
#[test]
fn melody_tones_are_explained() {
    for g in heavy_genres() {
        let mut t = Nct::default();
        for seed in SEEDS {
            t.add(&nct(&generate(g, seed, &Options::default())));
        }
        let r = t.floating as f64 / t.total() as f64;
        assert!(r < 0.01, "{g:?}: 浮いた音 {r:.3} {t:?}");
    }
}

/// メロディ (主旋律・重ね・エコー・Pulse2 のハーモニー・ハモリ) はその時点のキーのスケールの音だけで作る。
/// スケール外の音は、明確に dim / sus のコードが鳴っている間のその構成音だけ (docs/melody.md 6.6。改善前は
/// 曲の 5〜9 割に、短調の V の導音・セカンダリードミナント・借用和音・転調の準備の構成音として出ていた)。
/// 転調の直前の小節は、新しいキーのスケールで書いた転調先へのアウフタクトも許す。
/// 旋律のように聞こえる単音の伴奏 (`follow: chord` / `chord_scale` のアルペジオ・ピチカートの単音) も同じ
/// (docs/melody.md 6.8。改善前は 100 シードでトランス 2006・big room 1844・ユーロビート 979・チップチューン 2304 音)。
/// また、彩りの和音 (dim / sus 以外の非ダイアトニック) の上で、強拍か 1 拍以上の音が構成音と半音でぶつからない
/// (Pulse2 を含む。改善前は Pulse2 だけ 100 シードで 339 音)。おまかせ 20 シードと、明るさの各段階 4 シード
#[test]
fn melody_stays_in_scale() {
    let mut bad = vec![];
    for g in heavy_genres() {
        let songs = (1..=20).map(|seed| (None, seed)).chain(
            super::mood::MOOD_LEVELS
                .iter()
                .flat_map(|&m| (1..=4).map(move |s| (Some(m), s))),
        );
        for (mood, seed) in songs {
            let opts = Options {
                mood,
                ..Options::default()
            };
            let s = generate(g, seed, &opts);
            let (mut outs, _, _) = stats::scale_outs(&s, stats::LINE_TRACKS);
            outs.extend(stats::chord_mono_outs(&s, &stats::chord_follow_tracks(&s)).0);
            for o in outs {
                if !(matches!(o.kind, stats::OutKind::Dim | stats::OutKind::Sus) && o.chord_tone)
                    && !chroma_ornament(&s, g, &o)
                {
                    bad.push(format!(
                        "{g:?} {mood:?} {seed}: {} 拍 {} の {} が {:?} の上でスケール外",
                        o.track, o.beat, o.midi, o.kind
                    ));
                }
            }
            for (t, beat, midi, dur) in stats::chromatic_rubs(&s) {
                bad.push(format!(
                    "{g:?} {mood:?} {seed}: {t} 拍 {beat} の {midi} ({dur} 拍) が彩りの和音と半音でぶつかる"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 曲のハモリの音 (リードに重ねた下の音) を、(セクション, ハモリ, その時点の主旋律の音) の組にする
pub(super) fn harm_notes(
    s: &crate::score::Score,
) -> Vec<(&crate::score::Section, stats::Ev, Option<stats::Ev>)> {
    let lead = stats::expand(s, "lead");
    stats::expand_harm(s, "lead")
        .into_iter()
        .map(|e| {
            // 4/4 のみ
            let bar = (e.beat / 4.0).floor() as u32 + 1;
            let sec = s
                .sections
                .iter()
                .find(|x| (x.at..x.at + x.bars).contains(&bar))
                .unwrap();
            // ハモリの頭で鳴っている主旋律の音 (伸ばしたハモリの上で動く音は [`harm_groups`] の検査で見る)
            let top = lead
                .iter()
                .find(|l| l.beat <= e.beat + 1e-6 && l.beat + l.dur > e.beat + 1e-6)
                .copied();
            (sec, e, top)
        })
        .collect()
}

/// ハモリの箇所: 時間の重なるか 16 分以内の隙間で続くハモリの音をまとめた (頭の拍, 終わりの拍, 音数) の列 (docs/melody.md 6.10。
/// 1 箇所は頭の音と、和音のまま続く後続の 1〜2 拍の音)
pub(super) fn harm_groups(
    hs: &[(&crate::score::Section, stats::Ev, Option<stats::Ev>)],
) -> Vec<(f64, f64, usize)> {
    let mut ev: Vec<stats::Ev> = hs.iter().map(|h| h.1).collect();
    ev.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    let mut out: Vec<(f64, f64, usize)> = vec![];
    for e in ev {
        match out.last_mut() {
            Some(g) if e.beat <= g.1 + 0.25 + 1e-6 => {
                g.1 = g.1.max(e.beat + e.dur);
                g.2 += 1;
            }
            _ => out.push((e.beat, e.beat + e.dur, 1)),
        }
    }
    out
}

/// 主旋律をほぼ全部和音にしたセクション (docs/melody.md 6.13): ドロップ相当のセクションのうち、8 分以上の主旋律の音の頭で
/// ハモリが鳴っている割合が 6 割以上のものの (頭の拍, 終わりの拍, 割合)
pub(super) fn full_harm_sections(
    s: &crate::score::Score,
    hs: &[(&crate::score::Section, stats::Ev, Option<stats::Ev>)],
) -> Vec<(f64, f64, f64)> {
    let lead = stats::expand(s, "lead");
    s.sections
        .iter()
        .filter(|x| x.kind == crate::score::SectionKind::Drop)
        .filter_map(|x| {
            let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
            let ls: Vec<&stats::Ev> = lead
                .iter()
                .filter(|l| l.beat >= a - 1e-6 && l.beat < e - 1e-6 && l.dur >= 0.5 - 1e-6)
                .collect();
            let on = ls
                .iter()
                .filter(|l| {
                    hs.iter()
                        .any(|h| h.1.beat <= l.beat + 1e-6 && h.1.beat + h.1.dur > l.beat + 1e-6)
                })
                .count();
            let r = on as f64 / ls.len().max(1) as f64;
            (r >= 0.6).then_some((a, e, r))
        })
        .collect()
}

/// 主旋律の和音 (ハモリ): 盛り上がるセクション (ドロップ・サビ・チップチューンの 2 周目) にだけ、1 セクション
/// 8 小節あたり 2 箇所・1 曲 16 箇所まで。主旋律がトップノートで、重ねた音はコードトーン、主旋律・コードの構成音・
/// ベースと半音 (短 2 度 / 短 9 度) でぶつからない。合計の音量の跳ねは 2.5 dB 以内。曲のほぼ 8 割 (78%) 以上に入る
/// (構成の雛形でどのドロップも主旋律を抜く曲は数えない)
#[test]
fn lead_harmony() {
    let mut bad = vec![];
    let (mut songs, mut with) = (0, 0);
    for g in heavy_genres() {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let id = format!("{g:?} seed {seed}");
            let hs = harm_notes(&s);
            let bass = stats::expand(&s, "bass");
            // 雛形でどのドロップも主旋律を抜く曲 (`tpl_no_lead`。hard-techno の型 2) はハモリの置き場が無いので数えない
            if !tpl_no_lead(g, seed) {
                songs += 1;
                with += !hs.is_empty() as usize;
            }
            let lead = stats::expand(&s, "lead");
            for (sec, e, top) in &hs {
                let at = format!("{id} {} 拍 {}", e.beat, sec.name);
                // 伸ばしたハモリの上で動く主旋律の音もすべて上にあり、半音でぶつからない
                for l in lead
                    .iter()
                    .filter(|l| l.beat < e.beat + e.dur - 1e-6 && l.beat + l.dur > e.beat + 1e-6)
                {
                    let d = l.midi - e.midi;
                    if d <= 0 || [1, 11].contains(&d.rem_euclid(12)) {
                        bad.push(format!(
                            "{at}: 上で動く主旋律 {} とハモリ {}",
                            l.midi, e.midi
                        ));
                    }
                }
                if sec.kind != crate::score::SectionKind::Drop || sec.name.starts_with("synth riff")
                {
                    bad.push(format!("{at}: 盛り上がるセクションの外"));
                }
                let Some(top) = top else {
                    bad.push(format!("{at}: 主旋律が無い"));
                    continue;
                };
                if top.midi <= e.midi {
                    bad.push(format!("{at}: 主旋律がトップノートでない"));
                }
                let pc = e.midi.rem_euclid(12);
                if e.mask >> pc & 1 == 0 {
                    bad.push(format!("{at}: コードトーンでない"));
                }
                // 分数コードのベース音 (転回形の 3 度など) を重ねない (docs/harmony.md 12.6)
                let bar = (e.beat / 4.0) as u32 + 1;
                let slash = s.chords.iter().find_map(|c| {
                    let toks = c.prog.0.get(bar.checked_sub(c.at)? as usize)?;
                    let k = ((e.beat / 4.0).fract() * toks.len() as f64) as usize;
                    let key = s.key.iter().rfind(|k| k.at.bar <= bar)?;
                    toks[k]
                        .bass
                        .map(|(d, a)| key.root.midi + key.scale.semis(d - 1) + a)
                });
                if slash.is_some_and(|b| (b - pc).rem_euclid(12) == 0) {
                    bad.push(format!("{at}: 分数コードのベース音を重ねた"));
                }
                let semi = |x: i32| [1, 11].contains(&(pc - x).rem_euclid(12));
                let sounding = bass
                    .iter()
                    .filter(|b| b.beat < e.beat + e.dur - 1e-6 && b.beat + b.dur > e.beat + 1e-6);
                if semi(top.midi)
                    || (0..12).any(|x| e.mask >> x & 1 == 1 && semi(x))
                    || sounding.clone().any(|b| semi(b.midi))
                {
                    let bs: Vec<i32> = sounding.map(|b| b.midi).collect();
                    bad.push(format!(
                        "{at}: 半音の衝突 (ハモリ {} 主旋律 {} 構成音 {:012b} ベース {bs:?})",
                        e.midi, top.midi, e.mask
                    ));
                }
            }
            // 箇所 = 頭の音と和音のまま続く音のまとまり (docs/melody.md 6.10。以前は発音ごとに数えていた)
            // 主旋律をほぼ全部和音にした最後のドロップ (docs/melody.md 6.13) は箇所の上限の外
            // つながりは、16 分で切った音 (future-bass) を伸ばして見る (上の決まりは鳴る長さのまま)
            let long = uncut(s.clone());
            let lh = harm_notes(&long);
            let full = full_harm_sections(&long, &lh);
            let groups: Vec<_> = harm_groups(&lh)
                .into_iter()
                .filter(|g| !full.iter().any(|f| g.0 >= f.0 - 1e-6 && g.0 < f.1))
                .collect();
            for sec in &s.sections {
                let (a, e) = (
                    (sec.at - 1) as f64 * 4.0,
                    (sec.at + sec.bars - 1) as f64 * 4.0,
                );
                if full.iter().any(|f| (f.0 - a).abs() < 1e-6) {
                    continue;
                }
                let n = groups.iter().filter(|g| g.0 >= a && g.0 < e).count();
                if n > 2 * (sec.bars as usize / 8).max(1) {
                    bad.push(format!("{id} {}: ハモリ {n} 箇所", sec.name));
                }
            }
            if groups.len() > 16 {
                bad.push(format!("{id}: ハモリ {} 箇所", groups.len()));
            }
            // 合計の音量: 同時に重ねるのは 2 音まで、強さは主旋律 (100) の 6 割以下
            let mut per: std::collections::BTreeMap<i64, usize> = Default::default();
            for (_, e, _) in &hs {
                *per.entry((e.beat * 4.0).round() as i64).or_default() += 1;
            }
            let vmax = s
                .clips
                .iter()
                .filter(|(k, _)| stats::is_harm(k))
                .flat_map(|(_, c)| c.notes.iter().flat_map(|n| n.0.iter()))
                .filter_map(|t| match t {
                    crate::score::Token::Note { vel, .. } => Some(vel.unwrap_or(100)),
                    _ => None,
                })
                .max()
                .unwrap_or(0) as f64;
            let k = per.values().copied().max().unwrap_or(0) as f64;
            let jump = 10.0 * (1.0 + k * (vmax / 100.0).powi(2)).log10();
            if jump > 2.5 {
                bad.push(format!("{id}: 音量の跳ね {jump:.1} dB"));
            }
        }
    }
    // 8 割 (56 / 70) ちょうどだったので、経過音をコードに縛らない決まり (docs/melody.md 6.21) で主題が変わると 1 曲の
    // 出入りで割る (Psytrance seed 1 は最高音が低い主音になり重ねられる音が無い)。55 / 70 (78%) まで許す
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(with * 100 >= songs * 78, "ハモリのある曲 {with} / {songs}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ハモリは頭の音だけでなく後続の 1〜2 拍も和音のまま続け、確率でルートを伸ばしたまま上だけ動く (docs/melody.md 6.10)。
/// 6 ジャンル × 20 シードで、後続の音まで続く箇所が 4 割以上、伸ばしたハモリの上で主旋律が 2 音以上動く箇所が 5%〜7 割、
/// 続けるのは頭の主旋律の音の後 2 拍 (の次の拍の頭。6.14) まで
#[test]
fn harmony_holds() {
    let (mut groups, mut extended, mut held, mut beats) = (0usize, 0usize, 0usize, 0.0);
    let mut bad = vec![];
    for g in heavy_genres() {
        let (mut gg, mut ge, mut gh) = (0, 0, 0);
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let hs = harm_notes(&s);
            let lead = stats::expand(&s, "lead");
            let onsets = |a: f64, e: f64| {
                lead.iter()
                    .filter(|l| l.beat >= a - 1e-6 && l.beat < e - 1e-6)
                    .count()
            };
            // 主旋律をほぼ全部和音にした最後のドロップ (docs/melody.md 6.13) は「箇所」ではないので除く
            let full = full_harm_sections(&s, &hs);
            for gr in harm_groups(&hs)
                .into_iter()
                .filter(|g| !full.iter().any(|f| g.0 >= f.0 - 1e-6 && g.0 < f.1))
            {
                gg += 1;
                beats += gr.1 - gr.0;
                ge += (onsets(gr.0, gr.1) >= 2) as usize;
                // 続けるのは頭の主旋律の音の後 2 拍の次の拍の頭まで (拍に揃える。docs/melody.md 6.14)
                let he = lead
                    .iter()
                    .find(|l| l.beat <= gr.0 + 1e-6 && l.beat + l.dur > gr.0 + 1e-6)
                    .map_or(gr.0, |l| l.beat + l.dur);
                if hs.iter().any(|h| {
                    h.1.beat >= gr.0 - 1e-6
                        && h.1.beat < gr.1
                        && h.1.beat >= (he + 2.0).ceil() - 1e-6
                }) {
                    bad.push(format!(
                        "{g:?} {seed} 拍 {}: 頭の音の 2 拍後の次の拍より後に続く",
                        gr.0
                    ));
                }
            }
            gh += hs
                .iter()
                .filter(|h| {
                    !full
                        .iter()
                        .any(|f| h.1.beat >= f.0 - 1e-6 && h.1.beat < f.1)
                })
                .filter(|h| h.1.dur > 0.0 && onsets(h.1.beat, h.1.beat + h.1.dur) >= 2)
                .count();
        }
        println!(
            "{g:?}: 箇所 {gg}、後続まで続く {ge} ({:.2})、伸ばしたまま上が動く {gh} ({:.2})",
            ge as f64 / gg.max(1) as f64,
            gh as f64 / gg.max(1) as f64
        );
        (groups, extended, held) = (groups + gg, extended + ge, held + gh);
    }
    let (e, h) = (extended as f64 / groups as f64, held as f64 / groups as f64);
    println!(
        "全体: 箇所 {groups}、後続まで続く {e:.2}、伸ばしたまま {h:.2}、平均 {:.2} 拍",
        beats / groups as f64
    );
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(e >= 0.4, "{e}");
        assert!((0.05..=0.7).contains(&h), "{h}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 最後のドロップ (サビ) の主旋律をほぼ全部和音にする型 (docs/melody.md 6.13)。7 ジャンル × 30 シードで、ハモリのある曲の
/// 15〜40% に出て、出るのはハモリを付ける最後のセクション (最後のドロップ・サビ、チップチューンは最後の 2 周目以降の主題 A) だけ、
/// 8 分以上の主旋律の音の 7 割以上 (全体で 9 割以上) が和音。
/// ハモリの決まり (コードトーン・主旋律より下・半音でぶつからない・スケール内) は `lead_harmony`・`melody_stays_in_scale` で見る。
/// `--nocapture` でジャンルごとの出現率・和音の割合・最後のドロップの崩し (6.11) と重なった曲を出す
#[test]
fn last_drop_full_harmony() {
    let mut bad = vec![];
    let (mut with, mut full, mut cover) = (0, 0, 0.0);
    for g in heavy_genres() {
        let (mut gw, mut gf, mut gc, mut climbed) = (0, 0, 0.0, 0);
        for seed in 1..=30 {
            let s = uncut(generate(g, seed, &Options::default()));
            let hs = harm_notes(&s);
            if hs.is_empty() {
                continue;
            }
            gw += 1;
            let f = full_harm_sections(&s, &hs);
            let Some(&(_, _, r)) = f.first() else {
                continue;
            };
            gf += 1;
            gc += r;
            // ハモリを付ける最後のセクション (チップチューンは 2 周目以降の主題 A の最後) だけ
            if f.len() > 1 || hs.iter().any(|h| h.1.beat >= f[0].1 - 1e-6) {
                bad.push(format!("{g:?} {seed}: 最後のドロップ以外 {f:?}"));
            }
            if r < 0.7 {
                bad.push(format!("{g:?} {seed}: 和音の割合 {r:.2}"));
            }
            // 最後のドロップの崩し (docs/melody.md 6.11) と重なったか
            let plan = plan_for(g.def(), seed, &Options::default());
            let harm = Harm::new(plan.scale, &plan.chords);
            let mut mel = compose_melody(
                &plan,
                &harm,
                &mut Rng::new(mixed_seed(g.def(), seed), "melody"),
            );
            climbed += climb_last_drop(&plan, &harm, &mut mel) as usize;
        }
        println!(
            "{g:?}: ハモリのある曲 {gw}、ほぼ全部和音 {gf} ({:.0}%)、和音の割合 {:.2}、崩しと重なる {climbed}",
            100.0 * gf as f64 / gw.max(1) as f64,
            gc / gf.max(1) as f64
        );
        (with, full, cover) = (with + gw, full + gf, cover + gc);
    }
    let rate = full as f64 / with as f64;
    println!(
        "全体: {full} / {with} ({rate:.2})、和音の割合 {:.2}",
        cover / full as f64
    );
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!((0.15..=0.4).contains(&rate), "{rate}");
        assert!(cover / full as f64 >= 0.9, "{}", cover / full as f64);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 和音の区間は拍に揃える (docs/melody.md 6.14): ハモリの箇所 (`harm_groups`) の頭から遡って直近の拍の頭までと、
/// 終わりから次の拍の直前までに、和音にならない主旋律の音が無い。例外は 4 小節ブロックの最後の 8 分 (ベースのアプローチ
/// ノートで切る) と、決まり (コードトーン・半音・音程) を満たすハモリが無い音。8 ジャンル × 5 シードで頭・終わりとも 9 割以上。
/// `--nocapture` でジャンルごとの和音の音の割合・区間の長さの分布・拍に揃った割合を出す
#[test]
fn harmony_beat_aligned() {
    let (mut all_g, mut all_s, mut all_e) = (0, 0, 0);
    for g in heavy_genres() {
        let (mut on, mut total, mut gs, mut ss, mut es) = (0, 0, 0, 0, 0);
        let mut lens = [0usize; 5];
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let hs = harm_notes(&s);
            let lead = stats::expand(&s, "lead");
            let covered = |b: f64| {
                hs.iter()
                    .any(|h| h.1.beat <= b + 1e-6 && h.1.beat + h.1.dur > b + 1e-6)
            };
            total += lead.len();
            on += lead.iter().filter(|l| covered(l.beat)).count();
            // 区間の外側の、同じ拍の中に和音にならない主旋律の音があるか
            let gap = |a: f64, e: f64| {
                lead.iter()
                    .any(|l| l.beat >= a - 1e-6 && l.beat < e - 1e-6 && !covered(l.beat))
            };
            for gr in harm_groups(&hs) {
                gs += 1;
                let len = gr.1 - gr.0;
                lens[[1.0, 2.0, 3.0, 4.0]
                    .iter()
                    .take_while(|&&x| len > x + 1e-6)
                    .count()] += 1;
                ss += !gap(gr.0.floor(), gr.0) as usize;
                // 4 小節ブロックの最後の 8 分で切った終わりは揃っているとみなす
                let block = (gr.1 + 0.5) % 16.0 < 1e-6;
                es += (block || !gap(gr.1, gr.1.ceil())) as usize;
            }
        }
        println!(
            "{g:?}: 和音の音 {on}/{total} ({:.3})、箇所 {gs}、長さ ≤1/≤2/≤3/≤4/>4 拍 {lens:?}、頭が拍 {:.3}、終わりが拍 {:.3}",
            on as f64 / total.max(1) as f64,
            ss as f64 / gs.max(1) as f64,
            es as f64 / gs.max(1) as f64
        );
        (all_g, all_s, all_e) = (all_g + gs, all_s + ss, all_e + es);
    }
    let (s, e) = (all_s as f64 / all_g as f64, all_e as f64 / all_g as f64);
    println!("全体: 箇所 {all_g}、頭が拍 {s:.3}、終わりが拍 {e:.3}");
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(s >= 0.9 && e >= 0.9, "{s:.3} {e:.3}");
    }
}

/// アプローチノートの行き先: 臨時記号 (後置の # / b) 付きのルートは None
#[test]
fn bass_root_degree() {
    use crate::compose::internals::rhythm::root_degree;
    assert_eq!(root_degree("5"), Some(5));
    assert_eq!(root_degree("4(sus4)"), Some(4));
    assert_eq!(root_degree("6b(maj)"), None);
    assert_eq!(root_degree("4#"), None);
}

/// ベース (チップチューンは三角波) の小節ごとのリズムを、セクションの種類ごとに (4 分間隔だけで刻む小節, 音が 2 つ以上ある小節)
/// にまとめる。4 分間隔だけ = 小節内の発音の間隔がすべて 1 拍 (8 分裏の `bass_off`・4 分のウォーキングなど)
pub(super) fn quarter_bass_bars(s: &crate::score::Score) -> Vec<(String, usize, usize)> {
    let name = if s.genre == Genre::Chiptune.id() {
        "tri"
    } else {
        "bass"
    };
    let ev = stats::expand(s, name);
    let mut out: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for sec in &s.sections {
        for bar in sec.at..sec.at + sec.bars {
            let a = (bar - 1) as f64 * 4.0;
            let on: Vec<f64> = ev
                .iter()
                .filter(|e| e.beat >= a - 1e-6 && e.beat < a + 4.0 - 1e-6)
                .map(|e| e.beat)
                .collect();
            if on.len() < 2 {
                continue;
            }
            let q = on.windows(2).all(|w| (w[1] - w[0] - 1.0).abs() < 1e-6);
            let e = out.entry(format!("{:?}", sec.kind)).or_default();
            (e.0, e.1) = (e.0 + q as usize, e.1 + 1);
        }
    }
    out.into_iter().map(|(k, (q, n))| (k, q, n)).collect()
}

/// ベースのリズムパターン: ジャンルごとに 4 種類以上がシードとセクションで選ばれ、ジャンル間で分布が違う
/// (小節数の割合の全変動距離が 0.3 以上)。アプローチノートが入る。ダンス系は 4 分間隔だけで刻む小節が 3 割以下
/// (イントロは 5 割以下)。`--nocapture` で分布とセクションの種類ごとの 4 分間隔だけの小節の割合を出す
#[test]
fn bass_pattern_distribution() {
    let mut dist: Vec<BTreeMap<String, f64>> = vec![];
    let mut bad = vec![];
    // IBGM_GENRES で絞ったときは、絞ったジャンルどうしだけ比べる
    let hg = heavy_genres();
    for &g in &hg {
        let mut m: BTreeMap<String, f64> = BTreeMap::new();
        let mut fills = 0;
        // セクションの種類ごとの (4 分間隔だけの小節, ベースのある小節)
        let mut quarter: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for seed in SEEDS.iter().copied().chain(100..120) {
            let s = generate(g, seed, &Options::default());
            for (sec, q, n) in quarter_bass_bars(&s) {
                let e = quarter.entry(sec).or_default();
                (e.0, e.1) = (e.0 + q, e.1 + n);
            }
            for t in s
                .tracks
                .iter()
                .filter(|t| t.name == "bass" || t.name == "tri")
            {
                for p in t.clips.iter().filter(|p| p.param.is_none()) {
                    let c = &s.clips[&p.clip];
                    if p.clip.starts_with("fill_") {
                        fills += 1;
                        // 次のルートへのアプローチは、次のコードのベース音 (オクターブ記号の高さ) の 1〜2 半音下
                        if p.clip == "fill_bass_appr" {
                            let beat = (p.at.bar - 1) as f64 * 4.0 + 3.5;
                            let a = stats::expand(&s, &t.name)
                                .into_iter()
                                .find(|e| (e.beat - beat).abs() < 1e-6)
                                .map(|e| e.midi);
                            let oct = t
                                .clips
                                .iter()
                                .find(|q| q.param.is_none() && !q.clip.starts_with("fill_"))
                                .map_or(0, |q| q.octave);
                            let tgt = stats::bass_line(&s)
                                .into_iter()
                                .find(|b| b.bar == p.at.bar + 1)
                                .map(|b| b.midi + 12 * oct);
                            if !a.zip(tgt).is_some_and(|(a, t)| (1..=2).contains(&(t - a))) {
                                bad.push(format!(
                                    "{g:?} {seed} 小節 {}: アプローチ {a:?} → {tgt:?}",
                                    p.at.bar
                                ));
                            }
                        }
                        continue;
                    }
                    let name = p.clip.strip_suffix("_f").unwrap_or(&p.clip).to_string();
                    *m.entry(name).or_default() += p.loops as f64 * c.body_len() / 4.0;
                }
            }
        }
        let total: f64 = m.values().sum();
        m.values_mut().for_each(|v| *v /= total);
        let mut row: Vec<(String, f64)> = m.iter().map(|(k, v)| (k.clone(), *v)).collect();
        row.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!(
            "{g:?} (アプローチ {fills} 回): {}",
            row.iter()
                .map(|(k, v)| format!("{k} {:.0}%", v * 100.0))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let (q, n) = quarter
            .values()
            .fold((0, 0), |a, (q, n)| (a.0 + q, a.1 + n));
        println!(
            "  4 分間隔だけの小節 {:.0}% ({})",
            100.0 * q as f64 / n.max(1) as f64,
            quarter
                .iter()
                .map(|(k, (q, n))| format!("{k} {:.0}%", 100.0 * *q as f64 / (*n).max(1) as f64))
                .collect::<Vec<_>>()
                .join(", ")
        );
        // 4 分間隔だけで刻む小節 (8 分裏の `bass_off` など) に偏らない (感想「4 分音符のみのパターン以外が欲しい」)。
        // ユーロビートの 8 分の裏打ちとチップチューンのウォーキング・ハードスタイルのリバースベース (拍ごとの裏) は様式なので除く (ダブステップは別の担当の範囲で除く)。改善前はダンス系で全体 28〜38%、
        // イントロ 100%・セットアップ 72〜100%
        let intro = quarter
            .get("Intro")
            .map_or(0.0, |x| x.0 as f64 / x.1.max(1) as f64);
        if !matches!(
            g,
            Genre::Eurobeat | Genre::Chiptune | Genre::MelodicDubstep | Genre::Euphoric
        ) && (q as f64 > 0.3 * n as f64 || intro > 0.5)
        {
            bad.push(format!(
                "{g:?}: 4 分間隔だけの小節 {q} / {n}、イントロ {intro:.2}"
            ));
        }
        // アウトロの締め (bass_hit / bass_kime) と持続音を除いて 4 種類以上
        let kinds = m
            .keys()
            .filter(|k| !matches!(k.as_str(), "bass_hit" | "bass_kime" | "tri_half"))
            .count();
        if kinds < 4 {
            bad.push(format!("{g:?}: {kinds} 種類"));
        }
        // ダブステップのウォブルとトラップの 808 (スライドで渡す) は次のルートへのアプローチを置かない (以前のアプローチは
        // 4 つ打ちのセットアップ・イントロのベースだけだった。ベースを抜いた導入にした後は 0。issue #8・#9)
        if fills == 0 && !matches!(g, Genre::MelodicDubstep | Genre::Trap) {
            bad.push(format!("{g:?}: アプローチノートが無い"));
        }
        dist.push(m);
    }
    for i in 0..dist.len() {
        for j in i + 1..dist.len() {
            let keys: BTreeSet<&String> = dist[i].keys().chain(dist[j].keys()).collect();
            let tv: f64 = keys
                .iter()
                .map(|k| (dist[i].get(*k).unwrap_or(&0.0) - dist[j].get(*k).unwrap_or(&0.0)).abs())
                .sum::<f64>()
                / 2.0;
            println!("{:?}-{:?}: {tv:.2}", hg[i], hg[j]);
            if tv < 0.3 {
                bad.push(format!("{:?}-{:?}: 分布が近い {tv:.2}", hg[i], hg[j]));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 主旋律 (lead) のリズムの指標。選んだセクションの音を合計する (`lead_rhythm_report` と
/// `eurobeat_chorus_chops` で使う)
#[derive(Default, Debug, Clone)]
pub(super) struct LeadRhythm {
    pub(super) notes: usize,
    pub(super) bars: u32,
    /// 音価の数 [16 分, 8 分, 付点 8 分, 4 分, 付点 4 分以上] (音の長さそのもの。後ろの休符は含めない)
    pub(super) durs: [usize; 5],
    /// 2 拍以上伸ばす音の数と、そのうちフレーズ末 (4 小節単位の最後の小節で始まる音) の数
    pub(super) long: (usize, usize),
    /// 隣どうしが同じ高さの音の対の数 / 対の数
    pub(super) same: (usize, usize),
    /// 最長の音 (拍)
    pub(super) longest: f64,
    /// 音の鳴っている拍の合計 (次の音の頭で切る)
    pub(super) sounding: f64,
    /// 拍の裏で始まり次の拍頭をまたぐ音 (シンコペーション) の数
    pub(super) synco: usize,
    /// 小節内の 16 分位置ごとの発音数
    pub(super) onsets: [usize; 16],
}

impl LeadRhythm {
    pub(super) fn add(
        &mut self,
        s: &crate::score::Score,
        pick: impl Fn(&crate::score::Section) -> bool,
    ) {
        self.add_track(s, "lead", pick);
    }

    pub(super) fn add_track(
        &mut self,
        s: &crate::score::Score,
        track: &str,
        pick: impl Fn(&crate::score::Section) -> bool,
    ) {
        // 鳴っている粒で数える (ユーロビートのサビの 16 分の連打は 1 打ずつ)
        let ev = stats::expand_hits(s, track);
        for sec in s.sections.iter().filter(|x| pick(x)) {
            let (a, b) = (
                (sec.at - 1) as f64 * 4.0,
                (sec.at + sec.bars - 1) as f64 * 4.0,
            );
            let v: Vec<&stats::Ev> = ev
                .iter()
                .filter(|e| e.beat >= a - 1e-9 && e.beat < b)
                .collect();
            self.bars += sec.bars;
            for (i, e) in v.iter().enumerate() {
                self.notes += 1;
                let d = (e.dur * 4.0).round() as i32;
                self.durs[match d {
                    ..=1 => 0,
                    2 => 1,
                    3 => 2,
                    4 => 3,
                    _ => 4,
                }] += 1;
                if d >= 8 {
                    self.long.0 += 1;
                    self.long.1 += (((e.beat - a) / 4.0).floor() as i32 % 4 == 3) as usize;
                }
                self.longest = self.longest.max(e.dur);
                let next = v.get(i + 1).map_or(b, |x| x.beat);
                self.sounding += e.dur.min(next - e.beat).max(0.0);
                let pos = ((e.beat - a) * 4.0).round() as i32;
                self.onsets[pos.rem_euclid(16) as usize] += 1;
                if pos % 4 != 0 && e.beat + e.dur > e.beat.floor() + 1.0 + 1e-9 {
                    self.synco += 1;
                }
                if let Some(x) = v.get(i + 1) {
                    self.same.1 += 1;
                    self.same.0 += (x.midi == e.midi) as usize;
                }
            }
        }
    }
    pub(super) fn share(&self, k: usize) -> f64 {
        self.durs[k] as f64 / self.notes.max(1) as f64
    }
    /// 8 分以下の音の割合
    pub(super) fn short(&self) -> f64 {
        self.share(0) + self.share(1)
    }
    pub(super) fn per_bar(&self) -> f64 {
        self.notes as f64 / self.bars.max(1) as f64
    }
    pub(super) fn rest(&self) -> f64 {
        1.0 - self.sounding / (self.bars as f64 * 4.0).max(1.0)
    }
}

/// ユーロビートのサビ (`sabi`) のセクション
pub(super) fn is_sabi(x: &crate::score::Section) -> bool {
    x.name.starts_with("sabi")
}

/// ユーロビートのサビの主旋律はシンセリフのように一部を 16 分の連打に刻む (docs/melody.md 6.12。刻む量は
/// docs/genres/eurobeat.md 8.8 で減らし、`eurobeat_melody_rhythm` で見る):
/// 連打の強弱が 3 種類以上。
/// B メロ (vox) はサビより音数が少ない (対比を残す)。改善前 (6.7 の 8 分主体) は 16 分 0.18・1 小節 7.4 音・同じ高さ 0.19
#[test]
fn eurobeat_chorus_chops() {
    let mut bad = vec![];
    for seed in SEEDS.iter().copied().chain(100..120) {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let mut r = LeadRhythm::default();
        r.add(&s, is_sabi);
        let id = format!("seed {seed}");
        // 連打の強弱 (3+3+2 のアクセント): 刻んだ clip のベロシティが 3 種類以上
        let vels: BTreeSet<Option<u8>> = s
            .clips
            .iter()
            .filter(|(k, _)| {
                stats::is_chop(k)
                    && !stats::is_harm(k)
                    && !stats::is_under(k)
                    && !stats::is_spread(k)
            })
            .flat_map(|(_, c)| c.notes.iter().flat_map(|n| n.0.iter()))
            .filter_map(|t| match t {
                crate::score::Token::Note { vel, .. } => Some(*vel),
                _ => None,
            })
            .collect();
        if vels.len() < 3 {
            bad.push(format!("{id}: 連打のベロシティ {vels:?}"));
        }
        let vox = stats::expand(&s, "vox");
        let bmelo: f64 = s
            .sections
            .iter()
            .filter(|x| x.name.starts_with("B melo"))
            .map(|x| {
                let (a, b) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
                vox.iter().filter(|e| e.beat >= a && e.beat < b).count() as f64 / x.bars as f64
            })
            .fold(0.0, f64::max);
        if bmelo >= r.per_bar() {
            bad.push(format!(
                "{id}: B メロ {bmelo:.1} 音/小節がサビ {:.1} 以上",
                r.per_bar()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn eurobeat_underpin() {
    const MIN_VERSE: f64 = 0.6;
    // シンセリフは曲ごとのぶれが大きい (seed 1〜200 で雛形の前 0.199〜、後 0.194〜。下端の分布は同じ)。見る 25 曲のうち
    // seed 108 が雛形で 0.251 → 0.248 になったので 0.24 (docs/genres/eurobeat.md 5 章)
    const MIN_RIFF: f64 = 0.24;
    let mut bad = vec![];
    for seed in SEEDS.iter().copied().chain(100..110) {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let id = format!("seed {seed}");
        for (track, min) in [("riff", MIN_RIFF), ("lead", MIN_VERSE), ("vox", MIN_VERSE)] {
            let main = stats::expand_hits(&s, track);
            let harm = stats::expand_harm(&s, track);
            let under = stats::expand_under(&s, track);
            for u in &under {
                let Some(m) = main.iter().find(|m| (m.beat - u.beat).abs() < 1e-6) else {
                    bad.push(format!(
                        "{id} {track}: {:.2} 拍の下支えに主旋律の打が無い",
                        u.beat
                    ));
                    continue;
                };
                let iv = m.midi - u.midi;
                if !(15..=21).contains(&iv)
                    || iv == 18
                    || u.midi < 40
                    || u.mask >> u.midi.rem_euclid(12) & 1 == 0
                {
                    bad.push(format!(
                        "{id} {track}: {:.2} 拍 主旋律 {} / 下支え {} (構成音 {:012b})",
                        u.beat, m.midi, u.midi, u.mask
                    ));
                }
            }
            let sounding = |v: &[stats::Ev], t: f64| {
                v.iter()
                    .any(|e| e.beat <= t + 1e-9 && t < e.beat + e.dur - 1e-9)
            };
            // 分散和音 (spread_euro) の打は和音を分けて鳴らした音として和音に数える
            let spread = stats::expand_spread(&s, track);
            let chord = main
                .iter()
                .filter(|m| {
                    sounding(&under, m.beat)
                        || sounding(&harm, m.beat)
                        || spread.iter().any(|x| (x.beat - m.beat).abs() < 1e-6)
                })
                .count();
            let share = chord as f64 / main.len().max(1) as f64;
            if !main.is_empty() && share < min {
                bad.push(format!("{id} {track}: 和音の打 {share:.2}"));
            }
        }
        // 下支えは主旋律 (連打の弱い打 70 以上) より弱い
        for (k, c) in s.clips.iter().filter(|(k, _)| stats::is_under(k)) {
            for t in c.notes.iter().flat_map(|n| n.0.iter()) {
                if let crate::score::Token::Note { vel, .. } = t
                    && vel.is_none_or(|v| v >= 70)
                {
                    bad.push(format!("{id}: {k} のベロシティ {vel:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーロビートの連打を分散和音にする展開 (docs/melody.md 6.15): 出る曲は `RATE` の範囲。分散した音は拍の頭に来ず、
/// そのとき鳴っている旋律の音 (連打をまとめた線) の 3〜9 半音下 (増 4 度を除く)・コードの構成音・MIDI 52 以上で、
/// 旋律の音より弱い。拍の頭は旋律の音のまま (同じ拍に分散した音があれば、拍の頭に旋律の打がある)
#[test]
fn eurobeat_spread() {
    const RATE: (f64, f64) = (0.3, 0.7);
    const SEEDS_N: u64 = 40;
    let mut bad = vec![];
    let mut hit = 0;
    for seed in 1..=SEEDS_N {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let id = format!("seed {seed}");
        let mut any = false;
        for track in ["lead", "vox"] {
            let spread = stats::expand_spread(&s, track);
            any |= !spread.is_empty();
            let line = stats::expand(&s, track);
            let hits = stats::expand_hits(&s, track);
            for x in &spread {
                let head = x.beat.floor();
                if (x.beat - head).abs() < 1e-6 {
                    bad.push(format!("{id} {track}: {:.2} 拍の分散和音が拍の頭", x.beat));
                }
                // そのときの旋律の音 (直前に始まった線の音。連打の最後の拍の残りは線の音の後ろにはみ出る)
                let Some(m) = line
                    .iter()
                    .rfind(|m| m.beat <= x.beat + 1e-9 && x.beat < m.beat + m.dur + 1.0 - 1e-9)
                else {
                    bad.push(format!(
                        "{id} {track}: {:.2} 拍で旋律の線が鳴っていない",
                        x.beat
                    ));
                    continue;
                };
                let iv = m.midi - x.midi;
                if !(3..=9).contains(&iv)
                    || iv == 6
                    || x.midi < 52
                    || x.mask >> x.midi.rem_euclid(12) & 1 == 0
                {
                    bad.push(format!(
                        "{id} {track}: {:.2} 拍 旋律 {} / 分散 {} (構成音 {:012b})",
                        x.beat, m.midi, x.midi, x.mask
                    ));
                }
                // 拍の頭が元の旋律の休符 (分散和音は拍の頭に来ないので、打が無いのは元から) なら見ない。
                // 休符をまたいで同じ高さをまとめた線 (`expand` の holed) の音は、そこでは鳴っていない
                let at_head: Vec<_> = hits
                    .iter()
                    .filter(|h| (h.beat - head).abs() < 1e-6)
                    .collect();
                if !at_head.is_empty()
                    && !at_head.iter().any(|h| h.midi == m.midi)
                    && m.beat <= head + 1e-9
                {
                    bad.push(format!("{id} {track}: {head} 拍の頭に旋律の打が無い"));
                }
            }
        }
        hit += any as usize;
        for (k, c) in s.clips.iter().filter(|(k, _)| stats::is_spread(k)) {
            for t in c.notes.iter().flat_map(|n| n.0.iter()) {
                if let crate::score::Token::Note { vel, .. } = t
                    && vel.is_none_or(|v| v >= 70)
                {
                    bad.push(format!("{id}: {k} のベロシティ {vel:?}"));
                }
            }
        }
    }
    let rate = hit as f64 / SEEDS_N as f64;
    println!("分散和音の出る曲 {hit} / {SEEDS_N}");
    if rate < RATE.0 || rate > RATE.1 {
        bad.push(format!("分散和音の出る曲 {rate:.2}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// メロディのコードに対する動き (docs/melody.md 6.16)。作曲直後 (仕上げ `tidy` の後) の主旋律 (lead・vox・keys) から数える
pub(super) struct Motion {
    /// 強拍 (1・3 拍目の頭) の音のコード内の位置の分布: 根音・3 度・5 度・7 度・9 度・11 度・13 度・その他
    pub strong: [f64; 8],
    /// 全部の音のコード内の位置の分布 (同じ区分)
    pub all: [f64; 8],
    /// 隣どうしの音程 (スケール段、±4 で丸める) の 2-gram の分布 (9 × 9)
    pub ngram: Vec<f64>,
    /// 2 小節ごとの輪郭の分布: 上行・下行・山・谷・平ら
    pub contour: [f64; 5],
    /// コードの変わり目で、新しいコードの頭の音が前のコードの頭の音と同じ高さ (共通音を保つ) 割合
    pub hold: f64,
    /// 素材ごとに選んだ動きの型
    pub kinds: Vec<melody::Motion>,
    /// キーのペンタトニックの音の割合
    pub penta: f64,
}

/// コード内の位置の区分 ([`Motion::strong`])
pub(super) fn chord_degree(h: &Harm, t: i32, step: i32) -> usize {
    match (h.pc(t, step) - h.chord(t).root).rem_euclid(12) {
        0 => 0,
        3 | 4 => 1,
        7 => 2,
        10 | 11 => 3,
        2 => 4,
        5 => 5,
        9 => 6,
        _ => 7,
    }
}

pub(super) fn motion(g: Genre, seed: u64) -> Motion {
    let plan = plan_for(g.def(), seed, &Options::default());
    let h = Harm::new(plan.scale, &plan.chords);
    let mut mel = compose_melody(
        &plan,
        &h,
        &mut Rng::new(mixed_seed(g.def(), seed), "melody"),
    );
    let mut strong = [0.0; 8];
    let mut all = [0.0; 8];
    let mut ngram = vec![0.0; 81];
    let mut contour = [0.0; 5];
    let (mut hold, mut changes) = (0.0, 0.0f64);
    let mut pent = 0.0;
    for name in ["lead", "vox", "keys"] {
        let Some(mt) = mel.tracks.get_mut(name) else {
            continue;
        };
        melody::tidy(&h, &mut mt.notes);
        let ns: Vec<melody::Note> = mt
            .notes
            .iter()
            .filter(|n| n.role != melody::Role::Pickup)
            .copied()
            .collect();
        for n in &ns {
            pent += melody::penta(&h, n.step) as i32 as f64;
            let d = chord_degree(&h, n.start, n.step);
            all[d] += 1.0;
            if n.start % (8 * S16) == 0 {
                strong[d] += 1.0;
            }
        }
        let iv: Vec<i32> = ns
            .windows(2)
            .filter(|w| w[1].start - w[0].end() <= 2 * S16)
            .map(|w| (w[1].step - w[0].step).clamp(-4, 4) + 4)
            .collect();
        for w in iv.windows(2) {
            ngram[(w[0] * 9 + w[1]) as usize] += 1.0;
        }
        // 2 小節ごとの輪郭
        let mut k = 0;
        while k < ns.len() {
            let w0 = ns[k].start / (2 * BAR);
            let j = (k..ns.len())
                .find(|&x| ns[x].start / (2 * BAR) != w0)
                .unwrap_or(ns.len());
            let v: Vec<i32> = ns[k..j].iter().map(|n| n.step).collect();
            if v.len() >= 3 {
                let (f, l) = (v[0], v[v.len() - 1]);
                let (hi, lo) = (*v.iter().max().unwrap(), *v.iter().min().unwrap());
                let c = if hi - lo <= 1 {
                    4
                } else if hi > f.max(l) + 1 {
                    2
                } else if lo < f.min(l) - 1 {
                    3
                } else if l > f {
                    0
                } else {
                    1
                };
                contour[c] += 1.0;
            }
            k = j;
        }
        // コードの変わり目: 隣り合うコードの区間で、それぞれ最初の骨格音 (コードトーン・テンションの役) が同じ高さか
        let mut prev: Option<(usize, i32)> = None;
        for n in ns
            .iter()
            .filter(|n| matches!(n.role, melody::Role::Chord | melody::Role::Tension))
        {
            let id = h.chord_id(n.start);
            match prev {
                Some((p, _)) if p == id => continue,
                Some((p, s)) if id == p + 1 => {
                    changes += 1.0;
                    hold += (s == n.step) as i32 as f64;
                }
                _ => {}
            }
            prev = Some((id, n.step));
        }
    }
    let norm = |v: &mut [f64]| {
        let s: f64 = v.iter().sum();
        if s > 0.0 {
            v.iter_mut().for_each(|x| *x /= s);
        }
    };
    let pent = pent / all.iter().sum::<f64>().max(1.0);
    norm(&mut strong);
    norm(&mut all);
    norm(&mut ngram);
    norm(&mut contour);
    Motion {
        strong,
        all,
        ngram,
        contour,
        hold: hold / changes.max(1.0),
        kinds: mel.motions.clone(),
        penta: pent,
    }
}

/// 分布どうしの余弦類似度
pub(super) fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let d: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let n = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    d / (n(a) * n(b)).max(1e-12)
}

/// キメ・最高潮の 7 度・9 度 (docs/melody.md 6.22) の決まり: 全ジャンルの主題で確率 1 にして掛け、置いた音 (`Role::Peak`) が
/// スケールの音・コードの 9 度か短 7 度 (短調系の曲は短 3 度の和音の 11 度・13 度も)・3 度と 5 度を持つ和音の上・鳴っている間に構成音と半音でぶつからない・次の音 (8 分以内)
/// が 2 度下のコードトーンか同じ高さのコードトーン・4 小節の最後の音でない (終止の音は動かさない) こと。確率 0 では何も変えない
#[test]
fn peak_tensions_rules() {
    let mut bad = vec![];
    let mut placed = 0;
    for g in GENRES {
        for seed in 1..=8 {
            let p = plan_for(g.def(), seed, &Options::default());
            let h = Harm::new(p.scale, &p.chords);
            let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g.def(), seed), "melody"));
            let Some(mt) = mel.tracks.get("lead") else {
                continue;
            };
            let mut base = mt.notes.clone();
            melody::tidy(&h, &mut base);
            for s in p.secs.iter().filter(|s| s.part == Drop) {
                let end = s.t() + s.bars as i32 * BAR;
                for ph in 0..s.bars.div_ceil(8) as i32 {
                    let a = s.t() + ph * 8 * BAR;
                    let r = (a, (a + 8 * BAR).min(end));
                    let mut rng = Rng::new(seed, "test");
                    let mut v = base.clone();
                    melody::peak_tensions(&mut rng, &h, &mut v, r, 0.0, &|_| true);
                    if v != base {
                        bad.push(format!("{g:?} {seed}: 確率 0 で主旋律が変わった"));
                    }
                    melody::peak_tensions(&mut rng, &h, &mut v, r, 1.0, &|_| true);
                    let ns: Vec<&melody::Note> = v
                        .iter()
                        .filter(|n| (r.0..r.1).contains(&n.start) && n.role != melody::Role::Pickup)
                        .collect();
                    for (i, n) in ns.iter().enumerate() {
                        if n.role != melody::Role::Peak {
                            continue;
                        }
                        placed += 1;
                        let id = format!("{g:?} {seed} 小節 {}", n.start / BAR + 1);
                        let c = h.chord(n.start);
                        let rubs = (n.start..n.end())
                            .step_by(S16 as usize)
                            .any(|t| !h.is_ct(t, n.step) && h.rubs(t, n.step));
                        // 短調系の曲では短 3 度の和音の 11 度と 13 度も
                        let minor = p.scale.semis(2) == 3;
                        let tension = match h.rel(n.start, n.step) {
                            2 | 10 => true,
                            5 => minor && c.tones.contains(&3),
                            9 => minor,
                            _ => false,
                        };
                        if n.acc != 0
                            || h.alt(n.start, n.step) != 0
                            || h.color(n.start)
                            || !tension
                            || !c.tones.contains(&7)
                            || rubs
                        {
                            bad.push(format!("{id}: 7 度・9 度でない / スケールの外 / ぶつかる"));
                        }
                        let q = ns.get(i + 1).filter(|q| q.start - n.end() <= 2 * S16);
                        let resolved = q.is_some_and(|q| {
                            (q.step == n.step - 1 || q.step == n.step) && h.is_ct(q.start, q.step)
                        });
                        if !resolved {
                            bad.push(format!("{id}: 解決しない"));
                        }
                        if q.is_none_or(|q| {
                            (q.start - r.0) / (4 * BAR) != (n.start - r.0) / (4 * BAR)
                        }) {
                            bad.push(format!("{id}: 4 小節の最後の音 (終止) を動かした"));
                        }
                    }
                }
            }
        }
    }
    assert!(placed > 100, "置いた 7 度・9 度が少ない ({placed})");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 7 度・9 度を強めに使うジャンル (`peak_tension` 1.0) は、ドロップの頂点とキメの音 (30 曲の合計) の 5% 以上が 7 度・9 度、
/// 短調系の曲だけでは 15% 以上が 7・9・11・13 度 (前は bigroom・jcore・happy-hardcore が 4〜10%。11 度・13 度を入れて 17〜22%)
/// (docs/melody.md 6.22。実測は 6〜41%。bigroom は短調の i の上で 9 度が短 3 度と半音でぶつかり、jcore は長い強拍の音が少ない)。強拍のコードトーンは
/// 30 曲の合計で 7 割以上 (1 曲ごとには振れが大きく、前から 7 割を割る曲がある。強拍の色のテンション `ThemeDef::color` を入れたジャンルは 6 割以上)。
/// 同じ seed で 2 回作ると同じ譜面
#[test]
fn peak_tensions_share() {
    let mut bad = vec![];
    for g in heavy_genres()
        .into_iter()
        .filter(|g| g.def().peak_tension >= 1.0)
    {
        let (mut ext, mut all, mut ct, mut strong) = (0, 0, 0, 0);
        let (mut mext, mut mall) = (0, 0);
        for seed in 1..=30 {
            let s = generate(g, seed, &Options::default());
            let r = stats::peak_tones(&s);
            ext += r.top_ext + r.kime_ext;
            all += r.tops + r.kimes;
            if s.key[0].scale.semis(2) == 3 {
                mext += r.top_ext + r.kime_ext;
                mall += r.tops + r.kimes;
            }
            ct += r.strong_ct;
            strong += r.strong;
            if seed == 1 && s != generate(g, seed, &Options::default()) {
                bad.push(format!("{g:?}: 同じ seed で譜面が変わる"));
            }
        }
        let share = ext as f64 / all.max(1) as f64;
        let cts = ct as f64 / strong.max(1) as f64;
        let minor = mext as f64 / mall.max(1) as f64;
        println!(
            "{g:?}: 短調系の曲の頂点・キメの 7・9・11・13 度 {:.0}%",
            minor * 100.0
        );
        if mall > 0 && minor < 0.15 {
            bad.push(format!(
                "{g:?}: 短調系の曲の頂点・キメの 7・9・11・13 度 {:.0}%",
                minor * 100.0
            ));
        }
        println!(
            "{g:?}: 頂点・キメの 7 度・9 度 {:.0}%、強拍のコードトーン {:.0}%",
            share * 100.0,
            cts * 100.0
        );
        // 強拍の色のテンション (`ThemeDef::color`。docs/melody_issues_plan.md M6-2) を入れたジャンルは、ユーザーの決定で強拍の
        // コードトーンの規則を上書きしたので 6 割以上
        let ct_min = if g.def().theme.color > 0.0 { 0.6 } else { 0.7 };
        if share < 0.05 || cts < ct_min {
            bad.push(format!(
                "{g:?}: 頂点・キメの 7 度・9 度 {:.0}%、強拍のコードトーン {:.0}%",
                share * 100.0,
                cts * 100.0
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 主題の作り方だけを変えた定義 (型違いの定義も)
pub(super) fn with_theme(
    def: &'static GenreDef,
    f: fn(&mut melody::ThemeDef),
) -> &'static GenreDef {
    let mut d = GenreDef {
        variant: def.variant.map(|(v, p)| (with_theme(v, f), p)),
        ..def.clone()
    };
    f(&mut d.theme);
    Box::leak(Box::new(d))
}

/// 区切りの前と山の持ち上げ (`ThemeDef::lift_edge`・`lift_peak`。docs/melody.md 6.30): リズムは変えず、動かすのは最後のドロップの
/// 最後の 8 小節の 3〜7 小節目 (山) と、セクションの終わりの 3 小節 (区切り) だけ。山は曲でただ 1 つの最高音、区切りの前は上がるが
/// 最後のドロップより低い。どちらも動かすのは 7 段 (1 オクターブ) まで。山が動く曲も区切りが動く曲も、あれば無いものもある
#[test]
fn lift_rises_to_one_peak() {
    use crate::compose::internals::lift;
    const N: usize = 60;
    let mut bad = vec![];
    for g in heavy_genres() {
        let th = &g.def().theme;
        if th.lift_edge <= 0.0 && th.lift_peak <= 0.0 {
            continue;
        }
        let (mut peaks, mut edges) = (0, 0);
        for seed in 1..=N as u64 {
            let p = plan_for(g.def(), seed, &Options::default());
            let h = Harm::new(p.scale, &p.chords);
            let mut rng = Rng::new(mixed_seed(g.def(), seed), "melody");
            let mut mel = compose_melody(&p, &h, &mut rng);
            let climbed = climb_last_drop(&p, &h, &mut mel);
            // (トラック, 頭, 長さ) → (段, 主音からの半音)
            let notes = |mel: &crate::compose::Mel| -> BTreeMap<(&str, i32, i32), (i32, i32)> {
                let mut v = BTreeMap::new();
                for (t, mt) in &mel.tracks {
                    for n in &mt.notes {
                        let up = p.key_off((n.start.max(0) / BAR) as u32 + 1);
                        v.insert(
                            (*t, n.start, n.len),
                            (n.step, p.scale.semis(n.step) + n.acc + up),
                        );
                    }
                }
                v
            };
            let last = p
                .secs
                .iter()
                .rfind(|s| s.kind() == SectionKind::Drop)
                .unwrap();
            let (a, e) = (last.t(), last.t() + last.bars as i32 * BAR);
            let old = notes(&mel);
            if !climbed {
                lift::peak(&p, &h, &mut mel);
            }
            let mid = notes(&mel);
            lift::edges(&p, &h, &mut mel);
            let new = notes(&mel);
            let id = format!("{} {seed}", g.name());
            let moved = |x: &BTreeMap<(&'static str, i32, i32), (i32, i32)>,
                         y: &BTreeMap<_, (i32, i32)>| {
                (x.iter())
                    .filter(|(k, v)| y[*k] != **v)
                    .map(|(k, v)| (*k, *v))
                    .collect::<Vec<_>>()
            };
            if !old.keys().eq(new.keys()) {
                bad.push(format!("{id}: リズムが変わった"));
                continue;
            }
            let (pk, ed) = (moved(&mid, &old), moved(&new, &mid));
            (peaks, edges) = (
                peaks + !pk.is_empty() as usize,
                edges + !ed.is_empty() as usize,
            );
            for (k, v) in &pk {
                if !(e - 6 * BAR..e - BAR).contains(&k.1) || v.0 - old[k].0 > 7 {
                    bad.push(format!("{id}: 山 {k:?} {:?} → {v:?}", old[k]));
                }
            }
            let top =
                |r: &dyn Fn(i32) -> bool| (mid.iter()).filter(|(k, _)| r(k.1)).map(|x| x.1.1).max();
            let max = top(&|_| true).unwrap();
            if !pk.is_empty() && mid.values().filter(|v| v.1 == max).count() != 1 {
                bad.push(format!("{id}: 山が 1 つでない"));
            }
            for (k, v) in &ed {
                let s = p
                    .secs
                    .iter()
                    .find(|s| (s.t()..s.t() + s.bars as i32 * BAR).contains(&k.1))
                    .unwrap();
                let end = s.t() + s.bars as i32 * BAR;
                if s.at == last.at
                    || k.1 < end - 3 * BAR
                    || v.0 - mid[k].0 > 7
                    || Some(v.1) >= top(&|t| (a..e).contains(&t)) && *v > mid[k]
                {
                    bad.push(format!(
                        "{id}: 区切り {:?} {k:?} {:?} → {v:?}",
                        s.part, mid[k]
                    ));
                }
            }
        }
        println!("{g:?}: 山 {peaks}、区切り {edges} / {N}");
        for (what, n) in [("山", peaks), ("区切り", edges)] {
            if n * 5 < N || n * 10 > N * 9 {
                bad.push(format!("{g:?}: {what}が動く曲 {n} / {N}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 主題の頭の小節のリズムを散らす型 (`ThemeDef::grids`。docs/melody.md 6.25): 使うジャンルは、置き換えないときと比べて
/// 2 曲の出だし 1 小節が同じリズムになる確率が下がり、曲の中の反復が 1 ポイントを超えて減らない
#[test]
fn grids_spread_openings() {
    const SEEDS: u64 = 128;
    // 最初のドロップの主旋律の、頭から 16 小節のリズム (主旋律が入る小節から。小節ごとの音の位置)
    let cells = |def: &'static GenreDef, seed: u64| -> Vec<Vec<i32>> {
        let s = generate_draft(def, seed, &Options::default());
        let p = plan_for(def, seed, &Options::default());
        let lead = stats::expand(&s, "lead");
        for x in p.secs.iter().filter(|x| x.part == Part::Drop) {
            let mut v = vec![vec![]; x.bars as usize];
            for e in &lead {
                let t = ((e.beat - (x.at - 1) as f64 * 4.0) * 4.0).round() as i32;
                if let Some(c) = v.get_mut(t.div_euclid(16) as usize) {
                    c.push(t % 16);
                }
            }
            let mut v = v.split_off(v.iter().take_while(|c| c.is_empty()).count());
            // 途中から入る主題の、前の小節のアウフタクトは数えない
            if v.len() % 4 == 1 {
                v.remove(0);
            }
            v.truncate(16);
            v.retain(|c| !c.is_empty());
            if !v.is_empty() {
                return v;
            }
        }
        vec![]
    };
    // (出だしが同じ組の割合 %, 反復する小節の割合 %)
    let count = |def: &'static GenreDef| -> (f64, f64) {
        let songs: Vec<_> = (1..=SEEDS)
            .map(|seed| cells(def, seed))
            .filter(|v| !v.is_empty())
            .collect();
        let same: usize = songs
            .iter()
            .map(|a| songs.iter().filter(|b| a[0] == b[0]).count() - 1)
            .sum();
        let (mut rep, mut bars) = (0, 0);
        for v in &songs {
            bars += v.len();
            rep += v
                .iter()
                .filter(|c| v.iter().filter(|x| x == c).count() > 1)
                .count();
        }
        let n = songs.len();
        (
            100.0 * same as f64 / (n * (n - 1)) as f64,
            100.0 * rep as f64 / bars as f64,
        )
    };
    let mut bad = vec![];
    for g in heavy_genres() {
        let def = g.def();
        if def.theme.grids.is_empty() {
            continue;
        }
        let (was, now) = (count(with_theme(def, |t| t.grids = &[])), count(def));
        println!(
            "{g:?}: 一致 {:.1} → {:.1} %、反復 {:.1} → {:.1} %",
            was.0, now.0, was.1, now.1
        );
        if now.0 >= was.0 || now.1 < was.1 - 1.0 {
            bad.push(format!("{g:?}: {was:?} → {now:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 主旋律が最も長く鳴る区間 (`parts`。トラック `track`) の頭 16 小節の (16 分の位置, 段)
fn vocab_line(def: &'static GenreDef, seed: u64, parts: &[Part], track: &str) -> Vec<(i32, i32)> {
    use super::bar_head::{BarCx, deg};
    let s = generate_draft(def, seed, &Options::default());
    let p = plan_for(def, seed, &Options::default());
    let ev = stats::expand(&s, track);
    let mut best: Vec<(i32, i32)> = vec![];
    for x in p.secs.iter().filter(|x| parts.contains(&x.part)) {
        let (a, b) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let sec = || ev.iter().filter(|e| (a..b).contains(&(e.beat + 1e-6)));
        let Some(a) = sec().next().map(|e| (e.beat / 4.0 + 1e-6).floor() * 4.0) else {
            continue;
        };
        let mut v = BTreeMap::new();
        for e in sec().filter(|e| e.beat < a + 64.0 - 1e-6) {
            let bar = (e.beat / 4.0 + 1e-6) as u32 + 1;
            let k = (s.key.iter().rev().find(|k| k.at.bar <= bar)).unwrap_or(&s.key[0]);
            let cx = BarCx {
                key_root: k.root.midi,
                scale: k.scale,
                root: 0,
                tones: vec![],
            };
            let top = v
                .entry(((e.beat - a) * 4.0).round() as i32)
                .or_insert(i32::MIN);
            *top = deg(e.midi, &cx).max(*top);
        }
        let bars = |v: Option<i32>| v.map_or(0, |t| t / 16 + 1);
        if bars(v.keys().last().copied()) > bars(best.last().map(|x| x.0)) {
            best = v.into_iter().collect();
        }
    }
    best
}

/// 小節の動きの型 (`ThemeDef::moves`。docs/melody.md 6.27): 使うジャンルは、型を掛けないときと比べて、よく出る動きへの偏りと
/// 曲どうしの似具合が減り、リズムの同じ小節が同じ向きに動く割合が増え、同じ高さの反復は減らない
#[test]
fn moves_spread_shapes() {
    type Line = Vec<(i32, i32)>;
    const SEEDS: u64 = 60;
    const NAMES: [&str; 11] = [
        "動き 3 つの上位 10 種 %",
        "曲どうしの重なり %",
        "形の混ざり方の違い %",
        "同じ高さの反復 %",
        "同じリズムの小節の向きの一致 %",
        "2 度だけの動き 4 つ %",
        "1 小節の形の数",
        "16 小節の平坦 %",
        "小節の頭のジグザグ %",
        "高さの変わった曲 %",
        "音の位置の変わった曲 %",
    ];
    fn hist<K: Ord>(v: impl Iterator<Item = K>) -> BTreeMap<K, f64> {
        let mut h = BTreeMap::new();
        v.for_each(|k| *h.entry(k).or_insert(0.0) += 1.0);
        let n: f64 = h.values().sum();
        h.values_mut().for_each(|x| *x /= n);
        h
    }
    fn mean(v: impl Iterator<Item = f64>) -> f64 {
        let v: Vec<f64> = v.filter(|x| x.is_finite()).collect();
        v.iter().sum::<f64>() / v.len() as f64
    }
    // 2 曲ずつの分布の重なりの平均
    fn within<K: Ord>(h: &[BTreeMap<K, f64>]) -> f64 {
        let both = |a: &BTreeMap<K, f64>, b: &BTreeMap<K, f64>| {
            (a.iter())
                .map(|(k, p)| p.min(*b.get(k).unwrap_or(&0.0)))
                .sum::<f64>()
        };
        let pairs = (0..h.len()).flat_map(|i| (0..i).map(move |j| (i, j)));
        100.0 * mean(pairs.map(|(i, j)| both(&h[i], &h[j])))
    }
    let moves = |v: &[(i32, i32)]| -> Vec<i32> {
        (v.windows(2).map(|w| w[1].1 - w[0].1).filter(|d| *d != 0)).collect()
    };
    let bars = |v: &Line| -> Vec<Line> {
        (0..16)
            .map(|b| {
                (v.iter().filter(|x| x.0 / 16 == b))
                    .map(|x| (x.0 % 16, x.1))
                    .collect()
            })
            .collect()
    };
    // 1 小節の形: 動かない・1 回・上りきり・下りきり・山・谷・往復・混合
    let shape = |m: &[i32]| {
        let turns = m.windows(2).filter(|w| (w[0] > 0) != (w[1] > 0)).count();
        match (m.len(), turns) {
            (n @ 0..=1, _) => n,
            (_, t @ 0..=1) => 2 + 2 * t + (m[0] > 0) as usize,
            (n, t) if t == n - 1 => 6,
            _ => 7,
        }
    };
    let measure = |songs: &[Line], old: &[Line]| -> [f64; 11] {
        // 主旋律が 8 小節に満たない曲 (主題が別の楽器の曲) は数えない
        let full: Vec<&Line> = (songs.iter())
            .filter(|v| v.last().is_some_and(|x| x.0 >= 6 * 16))
            .collect();
        let ms: Vec<Vec<i32>> = full.iter().map(|v| moves(v)).collect();
        let g3: Vec<_> = (ms.iter())
            .map(|m| hist(m.windows(3).map(|w| w.to_vec())))
            .collect();
        let mut all: BTreeMap<_, f64> = BTreeMap::new();
        for (k, p) in g3.iter().flatten() {
            *all.entry(k).or_default() += p / g3.len() as f64;
        }
        let mut top: Vec<f64> = all.into_values().collect();
        top.sort_by(|a, b| b.total_cmp(a));
        // 大きさの組 (2 度・3 度・4 度以上) と向き
        let g4: Vec<_> = (ms.iter())
            .map(|m| {
                hist(
                    (m.windows(4)).map(|w| w.iter().map(|d| (*d).clamp(-3, 3)).collect::<Vec<_>>()),
                )
            })
            .collect();
        let shapes: Vec<_> = (full.iter())
            .map(|v| hist((bars(v).iter().filter(|b| !b.is_empty())).map(|b| shape(&moves(b)))))
            .collect();
        let per = |f: &dyn Fn(&[Line]) -> f64| mean(full.iter().map(|v| f(&bars(v))));
        let same = |f: &dyn Fn(&Line, &Line) -> Option<bool>, back: usize, b: &[Line]| {
            let c: Vec<bool> = (0..b.len())
                .flat_map(|i| (i.saturating_sub(back)..i).map(move |j| (i, j)))
                .filter_map(|(i, j)| f(&b[i], &b[j]))
                .collect();
            100.0 * c.iter().filter(|x| **x).count() as f64 / c.len() as f64
        };
        let pits = |b: &Line| -> Vec<i32> { b.iter().map(|x| x.1).collect() };
        let pos = |b: &Line| -> Vec<i32> { b.iter().map(|x| x.0).collect() };
        let dirs = |b: &Line| -> Vec<i32> { moves(b).iter().map(|d| d.signum()).collect() };
        let quarters = |v: &Line| -> [f64; 4] {
            [0, 1, 2, 3].map(|q| mean(v.iter().filter(|x| x.0 / 64 == q).map(|x| x.1 as f64)))
        };
        let flat = |v: &&Line| {
            let q = quarters(v);
            let mid = (q[1] + q[2]) / 2.0;
            !q.iter().any(|x| x.is_nan())
                && mid - q[0].max(q[3]) < 1.0
                && q[0].min(q[3]) - mid < 1.0
                && (q[3] - q[0]).abs() < 1.5
        };
        let zig = |b: &[Line]| {
            let h: Vec<i32> = b[..8].iter().filter_map(|b| Some(b.first()?.1)).collect();
            let d: Vec<i32> = h.windows(2).map(|w| (w[1] - w[0]).signum()).collect();
            (d.len() == 7 && d[0] != 0 && d.windows(2).all(|w| w[0] == -w[1])) as i32 as f64
        };
        let n = songs.len() as f64;
        let diff = |f: &dyn Fn(&Line, &Line) -> bool| {
            100.0 * songs.iter().zip(old).filter(|(a, b)| f(a, b)).count() as f64 / n
        };
        [
            100.0 * top.iter().take(10).sum::<f64>(),
            within(&g4),
            100.0 - within(&shapes),
            per(&|b| {
                let c: Vec<bool> = (1..b.len())
                    .filter(|&i| moves(&b[i]).len() >= 2)
                    .map(|i| (i.saturating_sub(4)..i).any(|j| pits(&b[i]) == pits(&b[j])))
                    .collect();
                100.0 * c.iter().filter(|x| **x).count() as f64 / c.len() as f64
            }),
            per(&|b| {
                same(
                    &|x, y| (x.len() >= 3 && pos(x) == pos(y)).then(|| dirs(x) == dirs(y)),
                    16,
                    b,
                )
            }),
            100.0
                * mean(ms.iter().map(|m| {
                    let w: Vec<bool> = (m.windows(4))
                        .map(|w| w.iter().all(|d| d.abs() == 1))
                        .collect();
                    w.iter().filter(|x| **x).count() as f64 / w.len() as f64
                })),
            per(&|b| {
                let k: BTreeSet<Vec<i32>> = b
                    .iter()
                    .filter(|b| b.len() >= 2)
                    .map(|b| moves(b))
                    .collect();
                k.len() as f64
            }),
            100.0 * full.iter().filter(|v| flat(v)).count() as f64 / full.len() as f64,
            100.0 * per(&zig),
            diff(&|a, b| a != b),
            diff(&|a, b| !a.iter().map(|x| x.0).eq(b.iter().map(|x| x.0))),
        ]
    };
    let mut bad = vec![];
    for g in heavy_genres() {
        let def = g.def();
        if def.theme.moves.is_empty() {
            continue;
        }
        let plain = with_theme(def, |t| t.moves = &[]);
        for (name, parts, track) in [
            ("主題", &[Part::Drop, Part::ThemeA][..], "lead"),
            ("A メロ", &[Part::Verse, Part::AMelo][..], "vox"),
        ] {
            // ユーロビートはサビだけ
            if name != "主題" && (def.form.shape != form::Shape::Song || def.family == Family::Euro)
            {
                continue;
            }
            let songs = |def| -> Vec<Line> {
                (1..=SEEDS)
                    .map(|seed| vocab_line(def, seed, parts, track))
                    .collect()
            };
            let (old, new) = (songs(plain), songs(def));
            let (was, now) = (measure(&old, &old), measure(&new, &old));
            println!("{g:?} {name}");
            for i in 0..NAMES.len() {
                println!("  {}: {:.1} → {:.1}", NAMES[i], was[i], now[i]);
            }
            let ok = now[0] <= was[0] * 0.85
                && now[1] < was[1]
                && now[3] >= was[3]
                && now[4] >= was[4] + 3.0
                && (def.theme.arcs.is_empty() || now[7] <= was[7] - 10.0);
            if !ok {
                bad.push(format!("{g:?} {name}: {was:.1?} → {now:.1?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーロビートのサビの動きの型 (docs/melody.md 6.28) は打点と長さを変えない: 型を掛けないときと比べて、主旋律のトラックの打
/// (刻みと、分散和音に移した打を含む) の頭と長さが、全曲・全部のサビで一致する
#[test]
fn euro_moves_keep_rhythm() {
    let def = Genre::Eurobeat.def();
    let plain = with_theme(def, |t| t.moves = &[]);
    let hits = |def, seed| -> Vec<(i64, i64, i32)> {
        let s = generate_draft(def, seed, &Options::default());
        let p = plan_for(def, seed, &Options::default());
        let mut v: Vec<_> = (stats::expand_hits(&s, "lead").into_iter())
            .filter(|e| {
                (p.secs.iter().filter(|x| x.part == Part::Drop)).any(|x| {
                    let a = (x.at - 1) as f64 * 4.0;
                    (a..a + x.bars as f64 * 4.0).contains(&(e.beat + 1e-6))
                })
            })
            .map(|e| {
                let q = |x: f64| (x * 48.0).round() as i64;
                (q(e.beat), q(e.dur), e.midi)
            })
            .collect();
        v.sort();
        v
    };
    let (mut bad, mut moved) = (vec![], 0);
    for seed in 1..=128 {
        let (a, b) = (hits(plain, seed), hits(def, seed));
        moved += (a != b) as usize;
        let rhythm =
            |v: &[(i64, i64, i32)]| -> Vec<(i64, i64)> { v.iter().map(|x| (x.0, x.1)).collect() };
        let (x, y) = (rhythm(&a), rhythm(&b));
        if x != y {
            let n = x.iter().filter(|t| !y.contains(t)).count();
            let k = x.iter().find(|t| !y.contains(t));
            bad.push(format!(
                "seed {seed}: {} → {} 打、違い {n} (最初 {k:?})",
                x.len(),
                y.len()
            ));
        }
    }
    println!("高さの変わった曲 {moved} / 128");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(moved >= 48);
}

/// 句の終わりの返し (`reply`。docs/melody.md 6.26): 使うジャンルは曲の 3〜8 割で、句末を空けて別の楽器が返す。空けた句末の
/// 9 割以上に返しが入り、返す句末は全体の 6 割まで (毎回は返さない)。返しは主旋律と重ならず、コードトーンで、主旋律より弱い。
/// 主旋律の音の頭は変わらない
#[test]
fn replies_fill_phrase_ends() {
    use crate::compose::reply::REPLY;
    const SEEDS: u64 = 64;
    let mut bad = vec![];
    for g in heavy_genres() {
        let def = g.def();
        if def.theme.reply == 0.0 {
            continue;
        }
        // 確率でなく楽器を外す (返す句末の抽選は、息継ぎをずらす所 (`ThemeDef::breath`) が避けるのにも使う)
        let off = with_theme(def, |t| t.reply_by = &[]);
        let (mut songs, mut ends, mut open, mut was, mut filled, mut notes) = (0, 0, 0, 0, 0, 0);
        let mut by = std::collections::BTreeMap::<String, usize>::new();
        for seed in 1..=SEEDS {
            let (s, s0) = (
                generate_draft(def, seed, &Options::default()),
                generate_draft(off, seed, &Options::default()),
            );
            let p = plan_for(def, seed, &Options::default());
            let sung = |s: &crate::score::Draft| -> Vec<stats::Ev> {
                ["lead", "lead_alt"]
                    .iter()
                    .flat_map(|t| stats::expand(s, t))
                    .collect()
            };
            let (lead, lead0) = (sung(&s), sung(&s0));
            // ハモリを除いた一番上の音
            let heads = |v: &[stats::Ev]| {
                let mut m = std::collections::BTreeMap::new();
                for e in v {
                    let top = m.entry((e.beat * 960.0).round() as i64).or_insert(e.midi);
                    *top = e.midi.max(*top);
                }
                m
            };
            if heads(&lead) != heads(&lead0) {
                let (a, b) = (heads(&lead0), heads(&lead));
                let d = (a.iter())
                    .find(|x| b.get(x.0) != Some(x.1))
                    .map(|x| (x.0 / 960 / 4 + 1, x.0 % 3840, x.1, b.get(x.0)));
                bad.push(format!("{g:?} seed {seed}: 主旋律の音の頭が変わる {d:?}"));
            }
            // [a, a + 2) 拍で鳴っている主旋律の音
            let busy = |v: &[stats::Ev], a: f64| {
                v.iter()
                    .any(|e| e.beat < a + 2.0 - 0.01 && e.beat + e.dur > a + 0.01)
            };
            // 返しの小節
            let mut at = std::collections::BTreeSet::new();
            for t in &s.tracks {
                for c in t.clips.iter().filter(|c| c.clip.starts_with(REPLY)) {
                    at.insert(c.at.bar);
                    let a = c.at.bar as f64 * 4.0 - 2.0;
                    if busy(&lead, a) {
                        bad.push(format!(
                            "{g:?} seed {seed} 小節 {}: 主旋律と重なる",
                            c.at.bar
                        ));
                    }
                    let ev: Vec<_> = stats::expand(&s, &t.name)
                        .into_iter()
                        .filter(|e| e.beat > a - 0.01 && e.beat < a + 2.0 - 0.01)
                        .collect();
                    notes += ev.len();
                    let ct = |e: &stats::Ev| e.mask >> e.midi.rem_euclid(12) & 1 == 1;
                    if !(3..=4).contains(&ev.len()) || !ev.iter().all(ct) {
                        bad.push(format!(
                            "{g:?} seed {seed} 小節 {} {}: コードトーン 3〜4 音でない {:?}",
                            c.at.bar,
                            t.name,
                            ev.iter()
                                .map(|e| (e.beat, e.midi, ct(e)))
                                .collect::<Vec<_>>()
                        ));
                    }
                    *by.entry(t.name.clone()).or_default() += 1;
                }
            }
            songs += !at.is_empty() as usize;
            for x in p.secs.iter().filter(|x| x.part == Part::Drop) {
                for bar in (x.at + 3..x.end()).step_by(4) {
                    let a = bar as f64 * 4.0 - 2.0;
                    // 主旋律のある句だけ
                    if !lead.iter().any(|e| e.beat >= a - 2.0 && e.beat < a + 2.0) {
                        continue;
                    }
                    ends += 1;
                    was += !busy(&lead0, a) as usize;
                    open += !busy(&lead, a) as usize;
                    filled += at.contains(&bar) as usize;
                }
            }
        }
        let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
        println!(
            "{g:?}: 返す曲 {:.0} %、句末 {ends} のうち空き {:.0} → {:.0} %・返し {:.0} %、1 回 {:.1} 音、楽器 {by:?}",
            pct(songs, SEEDS as usize),
            pct(was, ends),
            pct(open, ends),
            pct(filled, ends),
            notes as f64 / filled.max(1) as f64,
        );
        if !(30.0..=80.0).contains(&pct(songs, SEEDS as usize))
            || pct(filled, open - was.min(open)) < 90.0
            || pct(filled, ends) > 60.0
        {
            bad.push(format!("{g:?}: 割合が外れる"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 主題の先取り (`anticipate`。docs/melody.md 6.24): 使うジャンルは小節線をまたぐ音が 2 % 以上で、曲の半分前後が使う。
/// 使わないときと比べて曲の中の反復が 1 ポイントを超えて減らない。食った音は前の和音と半音でぶつからず、重ねたハモリも
/// 一緒に入る (小節の頭に取り残されない)
#[test]
fn anticipation_crosses_bars() {
    const SEEDS: u64 = 64;
    // (主題の音の数, またぐ音の数, 小節の数, 同じリズムがほかにもある小節の数, 前の和音とぶつかる音, 取り残されたハモリ)
    let count = |def: &'static GenreDef, seed: u64| -> [usize; 6] {
        let s = generate_draft(def, seed, &Options::default());
        let p = plan_for(def, seed, &Options::default());
        let mut out = [0; 6];
        let (lead, harm) = (stats::expand(&s, "lead"), stats::expand_harm(&s, "lead"));
        for x in p.secs.iter().filter(|x| x.part == Part::Drop) {
            let (a, bars) = ((x.at - 1) as f64 * 4.0, x.bars as usize);
            let mut cells = vec![vec![]; bars];
            for e in &lead {
                let t = ((e.beat - a) * 4.0).round() as i32;
                if !(0..16 * bars as i32).contains(&t) {
                    continue;
                }
                let bar = t as usize / 16;
                cells[bar].push(t % 16);
                out[0] += 1;
                let line = a + (bar + 1) as f64 * 4.0;
                if e.beat < line - 0.6 || e.beat + e.dur < line + 0.1 || bar + 1 == bars {
                    continue;
                }
                out[1] += 1;
                let on = |d: i32| e.mask >> (e.midi + d).rem_euclid(12) & 1 == 1;
                out[4] += (!on(0) && (on(1) || on(-1))) as usize;
                out[5] += harm.iter().any(|h| (h.beat - line).abs() < 0.05) as usize;
            }
            for w in cells.chunks(16) {
                out[2] += w.iter().filter(|c| !c.is_empty()).count();
                out[3] += w
                    .iter()
                    .filter(|c| !c.is_empty() && w.iter().filter(|x| x == c).count() > 1)
                    .count();
            }
        }
        out
    };
    let mut bad = vec![];
    for g in heavy_genres() {
        let def = g.def();
        if def.theme.ahead == 0.0 {
            continue;
        }
        // 先取りを使わない同じ定義
        let off = with_theme(def, |t| t.ahead = 0.0);
        let (mut on, mut was, mut songs, mut use_n) = ([0; 6], [0; 6], 0, 0);
        for seed in 1..=SEEDS {
            let (x, y) = (count(def, seed), count(off, seed));
            // 主題がリードで鳴る曲だけを数える
            songs += (x[0] > 0) as usize;
            use_n += (x[1] > y[1]) as usize;
            for k in 0..6 {
                on[k] += x[k];
                was[k] += y[k];
            }
        }
        let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
        let (cross, used) = (pct(on[1], on[0]), pct(use_n, songs));
        let (rep, rep0) = (pct(on[3], on[2]), pct(was[3], was[2]));
        println!(
            "{g:?}: またぐ音 {:.1} → {cross:.1} %、使う曲 {used:.0} %、反復 {rep0:.1} → {rep:.1} %、ぶつかる {} → {}、\
             取り残されたハモリ {} → {}",
            pct(was[1], was[0]),
            was[4],
            on[4],
            was[5],
            on[5]
        );
        if cross < 2.0
            || !(30.0..=80.0).contains(&used)
            || rep < rep0 - 1.0
            || on[4] > was[4]
            || on[5] > was[5]
        {
            bad.push(g);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// 弱起 1 つ: (始まり, 着地する小節の頭, 始まりから着地までの主旋律の音の頭, 踏む所)。位置は 1/48 拍。踏む所は始まりから着地までの
/// キックと着地。キックの無い区間は拍の頭
pub(super) type Lead = (i64, i64, Vec<i64>, Vec<i64>);

/// トラック `track` の弱起。clip のアウフタクトと、`old` (息継ぎをずらさない同じ曲) に無い 2 音以上が小節の頭の前にある所
/// (`Land`・`Through` は clip の中に入る)
pub(super) fn leads(s: &Draft, old: &Draft, track: &str) -> Vec<Lead> {
    let u = |b: f64| (b * 48.0).round() as i64;
    let on = |s: &Draft, t: &str| -> BTreeSet<i64> {
        // 刻んだ同じ高さの打も 1 打ずつ
        (stats::expand_hits(s, t).iter())
            .map(|e| u(e.beat))
            .collect()
    };
    let (new, was, kick) = (on(s, track), on(old, track), on(s, "kick"));
    let melody: BTreeSet<i64> = (["lead", "vox", "keys", "riff"].iter())
        .flat_map(|t| on(s, t))
        .collect();
    let mut heads: BTreeMap<i64, i64> = BTreeMap::new();
    for p in (s.tracks.iter().filter(|t| t.name == track)).flat_map(|t| &t.clips) {
        let c = &s.clips[&p.clip];
        let other = stats::is_harm(&p.clip) || stats::is_roll(&p.clip) || stats::is_under(&p.clip);
        if c.notes.is_some() && c.pickup > 0.0 && !other {
            for k in 0..p.loops {
                let t = beat_of(p.at) + k as f64 * c.body_len();
                heads.insert(u(t), u(t - c.pickup));
            }
        }
    }
    let end = new.last().map_or(0, |t| t / 192 + 1);
    // 8 小節の終わりには足さない
    for t in (2..end).step_by(2).filter(|b| b % 8 != 0).map(|b| b * 192) {
        // もとから音のある区切りは変えない (ユーロビートの刻み方の違いを、足した音に数えない)
        if was.range(t - 60..t).next().is_some() {
            continue;
        }
        let added: Vec<i64> = (new.range(t - 96..t).copied())
            .filter(|x| !was.contains(x))
            .collect();
        if added.len() >= 2 {
            let from = heads.entry(t).or_insert(t);
            *from = added[0].min(*from);
        }
    }
    (heads.into_iter())
        .filter_map(|(t, from)| {
            let mut notes: Vec<i64> = new.range(from..=t).copied().collect();
            let from = *notes.first().filter(|&&x| x < t)?;
            // 着地が次のセクションの別のトラック
            if notes.last() != Some(&t) && melody.contains(&t) {
                notes.push(t);
            }
            let mut beats: Vec<i64> = kick.range(from..=t).copied().collect();
            if beats.is_empty() {
                beats = (from..=t).filter(|x| x % 48 == 0).collect();
            }
            if beats.last() != Some(&t) {
                beats.push(t);
            }
            Some((from, t, notes, beats))
        })
        .collect()
}

/// 息継ぎの置き方 (`ThemeDef::breath`。docs/melody.md 6.29): 使うジャンルは、主題の 2・4 小節の区切りの直前 1 拍に音の頭が無い
/// 割合が、変えないときより 15 ポイント以上 (もとの空きが少ないジャンルは 3 分の 1 以上) 減り、8 小節の終わりの息継ぎは減らない。
/// 息継ぎをずらすために足した音の前後は 1 オクターブを超えて跳ばない。弱起はキックと着地を踏む。歌もの型は A メロも見る
#[test]
fn breath_leaves_two_bar_grid() {
    let mut bad = vec![];
    let lines = |def: &'static GenreDef, amelo: bool| -> Vec<Vec<(i32, i32)>> {
        let line = |seed| match amelo {
            false => vocab_line(def, seed, &[Part::Drop, Part::ThemeA], "lead"),
            true => vocab_line(def, seed, &[Part::Verse, Part::AMelo], "vox"),
        };
        (1..=60).map(line).collect()
    };
    let empty = |lines: &[Vec<(i32, i32)>]| -> [f64; 2] {
        let (mut n, mut free) = ([0; 2], [0; 2]);
        for line in lines {
            for t in (32..256).step_by(32) {
                let near = |a: i32, b: i32| line.iter().any(|x| (a..b).contains(&x.0));
                if near(t - 16, t) && near(t, t + 16) {
                    let k = (t == 128) as usize;
                    n[k] += 1;
                    free[k] += !near(t - 4, t) as usize;
                }
            }
        }
        [0, 1].map(|k| 100.0 * free[k] as f64 / n[k].max(1) as f64)
    };
    // (ジャンル, A メロか)。A メロに主旋律があるのは歌もの型だけ
    let mut cases = vec![];
    for g in heavy_genres() {
        if !g.def().theme.breath.is_empty() {
            cases.push((g, false));
            if g.def().form.shape == form::Shape::Song {
                cases.push((g, true));
            }
        }
    }
    for (g, amelo) in cases {
        let def = g.def();
        // 息継ぎを変える曲の割合 (混ぜる重みは 0.8、控えめは 0.4) に合わせて、減る幅も見る
        let moved: f64 = (def.theme.breath.iter())
            .filter(|b| b.0 != melody::Breath::Keep)
            .map(|b| b.1)
            .sum();
        let (old, new) = (
            lines(with_theme(def, |t| t.breath = &[]), amelo),
            lines(def, amelo),
        );
        let g = format!("{g:?}{}", if amelo { " の A メロ" } else { "" });
        let mut jumps = vec![];
        for (i, (o, v)) in old.iter().zip(&new).enumerate() {
            for t in (32..256).step_by(32) {
                let added = |x: i32| (t - 12..t).contains(&x) && !o.iter().any(|y| y.0 == x);
                for w in v.windows(2).filter(|w| w[1].0 <= t) {
                    if (added(w[0].0) || added(w[1].0)) && (w[1].1 - w[0].1).abs() > 7 {
                        jumps.push((i + 1, w[0], w[1]));
                    }
                }
            }
        }
        let wide = |v: &[Vec<(i32, i32)>]| {
            (v.iter())
                .filter(|v| v.windows(2).any(|w| (w[1].1 - w[0].1).abs() > 7))
                .count()
        };
        println!(
            "{g}: 1 オクターブを超える跳躍のある曲 {} → {}、足した音の前後 {jumps:?}",
            wide(&old),
            wide(&new)
        );
        bad.extend(jumps.iter().map(|x| format!("{g} {x:?}")));
        let (was, now) = (empty(&old), empty(&new));
        println!("{g}: 区切りの直前が空く割合 [2・4 小節, 8 小節] {was:.1?} → {now:.1?} %");
        assert!(
            now[0] <= was[0] - f64::min(15.0, was[0] / 3.0) * moved / 0.8 && now[1] >= was[1] - 0.1,
            "{g}: {was:.1?} → {now:.1?}"
        );
    }
    assert!(bad.is_empty(), "足した音の前後の跳躍: {bad:?}");
    // 弱起の始まりから着地まで: 拍の頭のキックと着地には必ず音の頭がある。拍の外のキック (その時だけのフィル) は 3 % まで抜けてよい
    for g in heavy_genres()
        .into_iter()
        .filter(|g| !g.def().theme.breath.is_empty())
    {
        let old = with_theme(g.def(), |t| t.breath = &[]);
        let (mut all, mut off) = (0, 0);
        for seed in 1..=30 {
            let draft = |def| generate_draft(def, seed, &Options::default());
            let (s, was) = (draft(g.def()), draft(old));
            for track in ["lead", "vox", "keys"] {
                for (_, t, notes, beats) in leads(&s, &was, track) {
                    all += 1;
                    let miss: Vec<i64> =
                        (beats.into_iter().filter(|b| !notes.contains(b))).collect();
                    off += miss.iter().any(|b| b % 48 != 0) as usize;
                    if miss.iter().any(|b| b % 48 == 0) {
                        bad.push(format!(
                            "{g:?} seed {seed} {track} {} 小節 {notes:?} に {miss:?} が無い",
                            t / 192 + 1
                        ));
                    }
                }
            }
        }
        println!("{g:?}: 弱起 {all}、拍の外のキックが抜けた所 {off}");
        assert!(off * 100 <= all * 3, "{g:?}: {off} / {all}");
    }
    assert!(bad.is_empty(), "弱起のキック: {bad:?}");
}
