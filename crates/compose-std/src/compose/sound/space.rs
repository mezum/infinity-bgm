//! 残響の共有 (docs/node_graph.md 9 章の段 7)。トラックごとに挿していたリバーブ・ディレイを外し、3 系統の共有のバス
//! (短い部屋 [`ROOM`]・長いホール [`HALL`]・テンポ同期のディレイ [`ECHO`]) への送り (fader の後) に替える。
//!
//! - 送りの量は、今のトラックのリバーブ・ディレイの `mix` × ジャンルの倍率 ([`ShareDef::scale`])。新しいリバーブは
//!   同じ mix で Freeverb と同じくらいの大きさに合わせてある (plugins-src/builtin/reverb の `level_matches_freeverb`)
//! - 行き先: リバーブの size が [`ShareDef::split`] 未満なら部屋、以上ならホール。ディレイはディレイのバスへ
//! - オートメーション: `mix` は送る量 (`send.<バス>`) に。`size`・`feedback` (ギャップの尾を切る) はバスのエフェクトへ
//!   移す。feedback は値の比で、size は RT60 の比が同じになるように写す。ディレイの `time` は、バスの時間の元にした
//!   トラックのものだけを移す
//! - 替えないもの: バスへ全部送っているトラック (オケヒの層)、変わり目の FX のトラック (ライザー・チャイム・インパクト
//!   など。1 拍のエコーやチャイムの 1 小節の残響は音作りの一部)、元の音を減らすリバーブ (dry < 1)、同じ種類を 2 つ以上
//!   挿したトラック、バスに挿したエフェクト。アルペジオ ([`OWN_ECHO`]) のディレイ。ジャンルの表 ([`ShareDef::own`])
//! - 返りのダッキング ([`ShareDef::pump`]): 残響ごとキックで沈むパッドを共有に移すとき、同じダッキングをバスの返りにも掛ける
//! - シマー ([`ShareDef::shimmer`]): 対象のトラックだけを別のホール ([`SHIMMER`]) へも送る (3 系統のホールに掛けると、同じバスのほかの音にも掛かる)
//! - ジャンルの `SoundDef::share` が None なら何もしない (出力不変)

use crate::compose::{HOLD_EDGE, Part, Plan, Sec};
use crate::fx::{FxSpec, ReverbAlgo};
use crate::score::{Clip, Curve, Draft, Envelope, Follow, Placement, Pos};

/// 短い部屋 (Dattorro のプレート) のバス
pub const ROOM: &str = "verb_room";
/// 長いホール (FDN) のバス
pub const HALL: &str = "verb_hall";
/// テンポ同期のディレイのバス
pub const ECHO: &str = "echo";
/// 主旋律のホールのバス (鳴っている間は返りを下げ、隙間で広がる。[`ShareDef::bloom`])
pub const BLOOM: &str = "verb_lead";
/// シマーのバス (ホールの帰還路で 1 オクターブ上を混ぜる。[`ShareDef::shimmer`])
pub const SHIMMER: &str = "verb_shim";

/// ジャンルごとの共有の空間 ([`super::SoundDef::share`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareDef {
    /// 部屋 (plate) の size (RT60 は 0.1 + 2.8·size^1.2 秒)
    pub room: f32,
    /// ホール (hall) の size (RT60 は 0.1 + 5.6·size^1.2 秒)
    pub hall: f32,
    /// トラックのリバーブの size がこれ未満なら部屋へ、以上ならホールへ
    pub split: f32,
    /// 返りの音量 (部屋, ホール)。トラックのリバーブ (Freeverb、lowcut 350・highcut 7000 Hz が多い) と同じ mix で
    /// 残響の大きさが揃うように
    pub ret: (f32, f32),
    /// 送りの量の倍率 (トラック名, リバーブ, ディレイ)。無いトラックは 1 倍
    #[serde(default, deserialize_with = "crate::compose::leak::de")]
    pub scale: &'static [(&'static str, f32, f32)],
    /// 自前のまま残すトラックのエフェクト (トラック名, `reverb` か `delay`)。時間・大きさのオートメーションがジャンルの音作りのもの
    #[serde(default, deserialize_with = "crate::compose::leak::de")]
    pub own: &'static [(&'static str, &'static str)],
    /// 返りのダッキング: パッドのリバーブの後ろにあるキックのダッキング (残響ごと拍で沈める) を、共有のリバーブの返りにも同じ形で
    /// 掛ける。値はパッドの送りの倍率 ([`ShareDef::scale`] の代わり。返りが沈み、送りもダッキングの後なので、その分多く送る)。
    /// 0 なら掛けない。同じバスを通るほかのトラックの残響も沈む
    #[serde(default)]
    pub pump: f32,
    /// シマー (docs/sound_issues_plan.md「P12」): 対象のトラックだけを、オクターブ上が積もるホール ([`SHIMMER`]) へも送る。
    /// (トラック名, 送る量のトラックのリバーブの `mix` に対する倍率, 送るセクション。空なら曲全体)。元の音と 3 系統への送りは変えない
    #[serde(default, deserialize_with = "crate::compose::leak::de")]
    pub shimmer: &'static [(&'static str, f32, &'static [Part])],
    /// 隙間で広がる残響 (docs/sound_design.md「隙間で広がる残響」): ホールへの送りを、これらのトラックの音で返りの下がる
    /// 専用のホール ([`BLOOM`]) に替えるトラック。`pump` のキックのダッキングは掛からない
    #[serde(default, deserialize_with = "crate::compose::leak::de")]
    pub bloom: &'static [&'static str],
}

impl ShareDef {
    /// 標準: 部屋 0.9 秒・ホール 3.1 秒。返りは部屋 −1 dB・ホール −3 dB (rawstyle seed 1 の snare・pad・vox・keys を、
    /// 前のトラックのリバーブと残響だけで比べて、部屋は +1.2 dB、ホールは +3.8〜4.0 dB 大きかった。ホールは入力の Side を狭めた分 1 dB 戻す)。送る量はトラックの mix のまま
    pub const STD: ShareDef = ShareDef {
        room: 0.35,
        hall: 0.6,
        split: 0.6,
        ret: (0.89, 0.7),
        scale: &[],
        own: &[],
        pump: 0.0,
        shimmer: &[],
        bloom: &[],
    };
    /// ハウス: ホールを 1.8 秒に縮め (トラックの Freeverb は 1.2〜2.4 秒)、size 0.5 以上 (主旋律・鍵盤・パッド) をホールへ。
    /// 送る量は、曲の中の残響の比が前と揃うように: 同じ mix だと主旋律・鍵盤は 2 dB、クラップは 5 dB、スネア・歌メロは 3 dB ほど湿る。
    /// 和音のこだまは、前はトラックの width が後ろで広げていた分 3〜6 dB 小さくなるので足す
    pub const HOUSE: ShareDef = ShareDef {
        hall: 0.37,
        split: 0.5,
        scale: &[
            ("lead", 0.8, 1.0),
            ("keys", 0.8, 1.0),
            ("keys_pno", 0.8, 1.0),
            ("clap", 0.6, 1.0),
            ("snare", 0.7, 1.0),
            ("vox", 0.75, 1.0),
            ("chords", 1.0, 1.5),
        ],
        ..ShareDef::STD
    };
}

/// 自前のディレイのまま残すトラック (アルペジオとその層)。付点などの時間はフレーズの一部なので、共有のディレイ
/// (リードの時間・帰還) に揃えない (ユーザーの決定 2026-12-19)。リバーブは共有のバスへ送る
const OWN_ECHO: &[&str] = &["arp", "pizz"];

/// 共有のリバーブへの入力の Side の倍率。送りは fader の後 (トラックの width の後) なので、width で広げたパッド・vox の
/// Side が大きいまま響き、真ん中の残響が前のトラックのリバーブ (Freeverb は入力をモノにまとめ、width はその後) より
/// 大きくなって主役を覆った (rawstyle seed 1 のビルドで pad の Mid が +9 dB)。0.3 なら左だけの音は残響も左に寄る (5 dB ほど)
const SPREAD: f32 = 0.3;
/// 共有のリバーブの返りの広がり (Side の倍率)。入力を狭めた分、返りの Side を広げて曲全体の広がりを前と同じくらいに
/// (前はトラックの width がリバーブの後にあり、残響の Side も広げていた)
const WIDTH: f32 = 1.6;

/// [`BLOOM`] の返りの倍率 (隙間で前より大きく響く分)
pub const BLOOM_RET: f32 = 1.5;

/// [`BLOOM`] の返りを下げるコンプ (docs/sound_design.md)。`track` の音 (fader の前) で検出する
fn bloom_comp(track: &str) -> FxSpec {
    FxSpec::Comp(crate::fx::Comp {
        threshold: -18.0,
        ratio: 4.0,
        attack: 5.0,
        release: 200.0,
        source: track.into(),
        ..Default::default()
    })
}

/// 共有のバスのエフェクト (`echo_from` はディレイの時間・帰還の元)
fn bus_fx(bus: &str, d: &ShareDef, echo_from: &crate::fx::Delay) -> FxSpec {
    match bus {
        ROOM => FxSpec::Reverb(crate::fx::Reverb {
            algo: ReverbAlgo::Plate,
            size: d.room,
            damp: 0.5,
            mix: 1.0,
            dry: 0.0,
            predelay: 15.0,
            lowcut: 300.0,
            highcut: 8000.0,
            modulation: 0.5,
            early: 0.6,
            spread: SPREAD,
            width: WIDTH,
            ..Default::default()
        }),
        HALL | BLOOM => FxSpec::Reverb(crate::fx::Reverb {
            algo: ReverbAlgo::Hall,
            size: d.hall,
            damp: 0.45,
            mix: 1.0,
            dry: 0.0,
            predelay: 30.0,
            lowcut: 250.0,
            highcut: 6500.0,
            modulation: 0.5,
            early: 0.4,
            spread: SPREAD,
            width: WIDTH,
            ..Default::default()
        }),
        // 帰還路を少し暗く・細く (ローパス・400 Hz のローカット)
        _ => FxSpec::Delay(crate::fx::Delay {
            mix: 1.0,
            dry: 0.0,
            damp: 0.4,
            lowcut: 400.0,
            ..echo_from.clone()
        }),
    }
}

/// `param` が `fx.<種類|番号>.<名前>` で、チェーンの `i` 番を指すなら名前
fn fx_param<'a>(param: &'a str, fx: &[FxSpec], i: usize) -> Option<&'a str> {
    let (sel, name) = param.strip_prefix("fx.")?.split_once('.')?;
    let at = match sel.parse::<usize>() {
        Ok(k) => k,
        Err(_) => fx.iter().position(|f| f.name() == sel)?,
    };
    (at == i).then_some(name)
}

/// 値を `f` で写した env clip (名前 `<元>~<tag>`) を足して、その名前を返す
fn mapped(
    clips: &mut std::collections::BTreeMap<String, Clip>,
    name: &str,
    tag: &str,
    f: impl Fn(f32) -> f32,
) -> String {
    let out = format!("{name}~{tag}");
    if !clips.contains_key(&out) {
        let mut c = clips[name].clone();
        if let Some(e) = &mut c.env {
            for p in &mut e.0 {
                p.1 = (f(p.1) * 1e4).round() / 1e4;
            }
        }
        clips.insert(out.clone(), c);
    }
    out
}

/// 値を `k` 倍した env clip (名前 `<元>~<k>`)。1 倍なら元のまま
fn scaled(clips: &mut std::collections::BTreeMap<String, Clip>, name: &str, k: f32) -> String {
    if k == 1.0 {
        return name.into();
    }
    mapped(clips, name, &format!("{}", (k * 1e4).round() / 1e4), |x| {
        x * k
    })
}

/// Freeverb の size → RT60 (秒。コムの平均の長さ 30.7 ms と帰還 0.7 + 0.28·size から。damp は除く)
fn freeverb_rt(size: f32) -> f32 {
    -3.0 * 0.0307 / (0.7 + 0.28 * size.clamp(0.0, 1.0)).log10()
}

/// バスのリバーブの size ↔ RT60 (plugins-src/builtin/reverb の `Space::rt` と同じ式)
fn bus_k(bus: &str) -> f32 {
    if bus == ROOM { 2.8 } else { 5.6 }
}

/// トラックの Freeverb の size のオートメーション (静的な値 `from`) を、バス (静的な値 `to`) の size に写す。
/// RT60 の比が同じになるように (ギャップで size を 0 へ下げると、Freeverb は RT60 が早く縮むのでそれに合わせる)
fn size_map(bus: &str, from: f32, to: f32) -> impl Fn(f32) -> f32 {
    let k = bus_k(bus);
    let rt_to = 0.1 + k * to.clamp(0.0, 1.0).powf(1.2);
    let rt_from = freeverb_rt(from);
    move |x| {
        let rt = rt_to * freeverb_rt(x) / rt_from;
        ((rt - 0.1).max(0.0) / k).powf(1.0 / 1.2).min(1.0)
    }
}

/// 作曲の最後 (`transition::throws` の後) に呼ぶ
pub fn apply(s: &mut Draft, p: &Plan) {
    if let Some(d) = p.genre.sound.share {
        // リバーブの mix を読むので、トラックのリバーブを外す前に
        let bus = shimmer(s, d, &p.secs);
        share(s, d);
        // 3 系統の後ろに足す (今ある送りの番号と足し合わせの順を変えない)
        s.buses.extend(bus);
    }
}

/// [`ShareDef::shimmer`] の送る量のオートメーションを足して、バスを返す。セクションを指定したトラックは、その外で送る量を 0 にする
/// (中で鳴った音の尾はそのまま減衰する)
fn shimmer(s: &mut Draft, d: &ShareDef, secs: &[Sec]) -> Option<crate::score::Bus> {
    let mut sends = vec![];
    for &(name, k, parts) in d.shimmer {
        let Some(t) = s.tracks.iter_mut().find(|t| t.name == name) else {
            continue;
        };
        let Some(mix) = t.fx.iter().find_map(|f| match f {
            FxSpec::Reverb(x) => Some(x.mix),
            _ => None,
        }) else {
            continue;
        };
        let amount = ((mix * k) as f64 * 1e4).round() as f32 / 1e4;
        if !parts.is_empty() {
            // 送るセクションの拍の範囲 (続くものはまとめる)
            let mut spans: Vec<(f64, f64)> = vec![];
            for x in secs.iter().filter(|x| parts.contains(&x.part)) {
                let (a, e) = ((x.at - 1) as f64 * 4.0, (x.end() - 1) as f64 * 4.0);
                match spans.last_mut() {
                    Some(l) if l.1 == a => l.1 = e,
                    _ => spans.push((a, e)),
                }
            }
            if spans.is_empty() {
                continue;
            }
            let mut pts = vec![(0.0, 0.0)];
            for &(a, e) in &spans {
                pts.extend([
                    (a, 0.0),
                    (a + HOLD_EDGE, amount),
                    (e - HOLD_EDGE, amount),
                    (e, 0.0),
                ]);
            }
            // 曲頭から送るときは 0 の点が重なる
            pts.dedup();
            let clip = format!("{SHIMMER}_{name}_{amount}");
            s.clips.entry(clip.clone()).or_insert_with(|| Clip {
                pickup: 0.0,
                notes: None,
                env: Some(Envelope(pts)),
                curve: Curve::Lin,
            });
            t.clips.push(Placement {
                clip,
                at: Pos::bar(1),
                loops: 1,
                ahead: 0.0,
                transpose: 0,
                octave: 0,
                follow: Follow::None,
                param: Some(format!("send.{SHIMMER}")),
            });
        }
        sends.push(crate::score::Send {
            track: name.into(),
            amount,
        });
    }
    (!sends.is_empty()).then(|| crate::score::Bus {
        name: SHIMMER.into(),
        volume: d.ret.1,
        pan: 0.0,
        fx: vec![FxSpec::Reverb(crate::fx::Reverb {
            algo: ReverbAlgo::Hall,
            size: d.hall,
            // 上へ移った層が早く消えないように、damp は低く
            damp: 0.2,
            mix: 1.0,
            dry: 0.0,
            predelay: 30.0,
            lowcut: 500.0,
            highcut: 8000.0,
            modulation: 0.5,
            spread: SPREAD,
            width: WIDTH,
            shimmer: 0.4,
            ..Default::default()
        })],
        from: vec![],
        sends,
        clips: vec![],
    })
}

fn share(s: &mut Draft, d: &ShareDef) {
    // バスへ全部送っているトラックと変わり目の FX は替えない
    let skip: Vec<String> = s
        .buses
        .iter()
        .flat_map(|b| b.from.clone())
        .chain(
            s.tracks
                .iter()
                .filter(|t| super::super::transition::is_fx_track(&t.name))
                .map(|t| t.name.clone()),
        )
        .collect();
    let one = |t: &crate::score::Track, name: &str| {
        t.fx.iter().filter(|f| f.name() == name).count() == 1
            && !d.own.contains(&(t.name.as_str(), name))
    };
    let echo_ok = |t: &crate::score::Track| {
        !skip.contains(&t.name) && !OWN_ECHO.contains(&t.name.as_str()) && one(t, "delay")
    };
    // ディレイのバスの時間・帰還の元: 主旋律、無ければ最初にディレイのあるトラック
    let src = s
        .tracks
        .iter()
        .filter(|t| echo_ok(t))
        .min_by_key(|t| t.name != "lead")
        .and_then(|t| {
            t.fx.iter().find_map(|f| match f {
                FxSpec::Delay(x) => Some((t.name.clone(), x.clone())),
                _ => None,
            })
        });
    // (バス, トラック, 量)・(バス, 配置)
    let mut sends: Vec<(&str, String, f32)> = vec![];
    let mut lanes: Vec<(&str, Placement)> = vec![];
    // 返りのダッキング (バス, パッドのダッキング)
    let mut pump: Option<(&str, FxSpec)> = None;
    for ti in 0..s.tracks.len() {
        let t = &s.tracks[ti];
        if skip.contains(&t.name) {
            continue;
        }
        let k = d.scale.iter().find(|x| x.0 == t.name);
        let pumped = d.pump > 0.0 && t.name == "pad";
        // (チェーンの番号, バス, 量の倍率, トラックの値, バスの値 (size か feedback))
        let mut moves: Vec<(usize, &str, f32, f32, f32)> = vec![];
        for (i, f) in t.fx.iter().enumerate() {
            match f {
                FxSpec::Reverb(x) if x.dry == 1.0 && one(t, "reverb") => {
                    let (bus, v) = if x.size < d.split {
                        (ROOM, d.room)
                    } else if d.bloom.contains(&t.name.as_str()) {
                        (BLOOM, d.hall)
                    } else {
                        (HALL, d.hall)
                    };
                    let amt = if pumped {
                        d.pump
                    } else {
                        k.map_or(1.0, |x| x.1)
                    };
                    moves.push((i, bus, amt, x.size, v));
                    if pumped && let Some(f) = t.fx[i..].iter().find(|f| f.name() == "duck") {
                        pump = Some((bus, f.clone()));
                        // 深さのオートメーション (キックが戻るビルドで少しずつ深く) も
                        let depth = |c: &&Placement| c.param.as_deref() == Some("fx.duck.depth");
                        lanes.extend(t.clips.iter().filter(depth).map(|c| (bus, c.clone())));
                    }
                }
                FxSpec::Delay(x) if echo_ok(t) => {
                    let fb = src.as_ref().map_or(x.feedback, |s| s.1.feedback);
                    moves.push((i, ECHO, k.map_or(1.0, |x| x.2), x.feedback, fb));
                }
                _ => {}
            }
        }
        if moves.is_empty() {
            continue;
        }
        let name = t.name.clone();
        let fx = t.fx.clone();
        let is_src = src.as_ref().is_some_and(|x| x.0 == name);
        let mut keep = vec![];
        let taped = t.clips.iter().any(|c| c.clip.starts_with("tape_dry"));
        for mut pl in std::mem::take(&mut s.tracks[ti].clips) {
            let hit = pl.param.as_deref().and_then(|q| {
                moves
                    .iter()
                    .find_map(|m| fx_param(q, &fx, m.0).map(|n| (*m, n.to_string())))
            });
            let Some(((i, bus, amt, from, to), n)) = hit else {
                keep.push(pl);
                continue;
            };
            match n.as_str() {
                // ギャップの間に返りを半分にする (form.rs の `gap_wet_*`) は、鳴っている残響ごと下げたいので、
                // バスのリバーブの mix (1) へも、トラックの値との比で写す (同じ形はどのトラックも同じ)。
                // ponytail: clip の名前で見分ける。ほかにも返りを下げる型が増えたら印を Placement に持たせる
                "mix" if pl.clip.starts_with("gap_wet_") => {
                    let m = match &fx[i] {
                        FxSpec::Reverb(x) => x.mix,
                        _ => continue,
                    };
                    // 送る量にも同じ形を残す (ギャップの間は入力を閉じているので、効くのは返りの方)。
                    // テープストップで送る量を絞ったパートは、その動きを崩さないように残さない
                    if !taped {
                        let mut send = pl.clone();
                        send.clip = scaled(&mut s.clips, &pl.clip, amt);
                        send.param = Some(format!("send.{bus}"));
                        keep.push(send);
                    }
                    pl.clip = scaled(&mut s.clips, &pl.clip, 1.0 / m.max(1e-3));
                    pl.param = Some(format!("fx.{}.mix", fx[i].name()));
                    lanes.push((bus, pl));
                }
                "mix" => {
                    pl.clip = scaled(&mut s.clips, &pl.clip, amt);
                    pl.param = Some(format!("send.{bus}"));
                    keep.push(pl);
                }
                "size" | "feedback" | "time" => {
                    if n == "time" && !is_src {
                        continue;
                    }
                    pl.clip = match n.as_str() {
                        "size" => mapped(&mut s.clips, &pl.clip, bus, size_map(bus, from, to)),
                        "feedback" => scaled(&mut s.clips, &pl.clip, to / from.max(1e-3)),
                        _ => pl.clip,
                    };
                    pl.param = Some(format!("fx.{}.{n}", fx[i].name()));
                    lanes.push((bus, pl));
                }
                // ほかのパラメータ (predelay など) はバスで共有するので外す
                _ => {}
            }
        }
        // 外した段より後ろの番号の書き方 (`fx.<番号>.…`) を詰める
        let gone: Vec<usize> = moves.iter().map(|m| m.0).collect();
        for pl in &mut keep {
            if let Some(q) = &pl.param
                && let Some((sel, rest)) = q.strip_prefix("fx.").and_then(|x| x.split_once('.'))
                && let Ok(i) = sel.parse::<usize>()
            {
                let j = i - gone.iter().filter(|&&g| g < i).count();
                pl.param = Some(format!("fx.{j}.{rest}"));
            }
        }
        let t = &mut s.tracks[ti];
        t.clips = keep;
        for (i, bus, amt, ..) in &moves {
            let mix = match &fx[*i] {
                FxSpec::Reverb(x) => x.mix,
                FxSpec::Delay(x) => x.mix,
                _ => unreachable!(),
            };
            sends.push((
                bus,
                name.clone(),
                ((mix * amt) as f64 * 1e4).round() as f32 / 1e4,
            ));
        }
        let mut i = 0;
        t.fx.retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
    }
    let echo_from = src.map_or_else(Default::default, |x| x.1);
    for bus in [ROOM, HALL, BLOOM, ECHO] {
        let mine: Vec<_> = sends.iter().filter(|x| x.0 == bus).collect();
        if mine.is_empty() {
            continue;
        }
        let mut clips: Vec<Placement> = vec![];
        for (_, pl) in lanes.iter().filter(|x| x.0 == bus) {
            // 同じパラメータ・同じ位置の配置は最初の 1 つ (ギャップの尾はどのトラックも同じ形)
            if !clips.iter().any(|c| c.param == pl.param && c.at == pl.at) {
                clips.push(pl.clone());
            }
        }
        s.buses.push(crate::score::Bus {
            name: bus.into(),
            volume: match bus {
                ROOM => d.ret.0,
                HALL => d.ret.1,
                BLOOM => d.ret.1 * BLOOM_RET,
                _ => 1.0,
            },
            pan: 0.0,
            fx: std::iter::once(bus_fx(bus, d, &echo_from))
                .chain(
                    d.bloom
                        .iter()
                        .filter(|x| bus == BLOOM && s.tracks.iter().any(|t| t.name == **x))
                        .map(|x| bloom_comp(x)),
                )
                .chain(pump.iter().filter(|x| x.0 == bus).map(|x| x.1.clone()))
                .collect(),
            from: vec![],
            sends: mine
                .iter()
                .map(|x| crate::score::Send {
                    track: x.1.clone(),
                    amount: x.2,
                })
                .collect(),
            clips,
        });
    }
    // 使わなくなった clip (トラックから外したオートメーション) を除く
    let used: std::collections::BTreeSet<String> = s
        .tracks
        .iter()
        .flat_map(|t| &t.clips)
        .chain(&s.master.clips)
        .chain(s.buses.iter().flat_map(|b| &b.clips))
        .map(|c| c.clip.clone())
        .collect();
    s.clips.retain(|k, _| used.contains(k));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 主旋律のリバーブ (大きい) とディレイ、スネアのリバーブ (小さい)、FX のディレイ: 前の 2 つはバスへの送りに、
    /// FX のディレイは残る。mix のオートメーションは送る量へ、size はバスへ RT60 の比で写る
    #[test]
    fn moves_to_buses() {
        let mut s = Draft::from_yaml(
            "title: t\ngenre: pianohouse\nbars: 8\ntempo: [{ at: 1, bpm: 120 }]\nkey: [{ at: 1, root: C, scale: major }]\n\
             clips: { n: { notes: \"1\" }, m: { env: 0=0.2 4=0.4 }, g: { env: 0=0.8 4=0 } }\ntracks:\n\
             - { name: lead, inst: { type: synth }, fx: [{ type: delay, time: 0.75, feedback: 0.3, mix: 0.1 }, { type: eq }, { type: reverb, size: 0.8, mix: 0.2 }], clips: [{ clip: n, at: 1 }, { clip: m, at: 2, param: fx.reverb.mix }, { clip: g, at: 3, param: fx.reverb.size }, { clip: m, at: 4, param: fx.eq.low }] }\n\
             - { name: snare, inst: { type: drum, kind: snare }, fx: [{ type: reverb, size: 0.42, mix: 0.14 }], clips: [{ clip: n, at: 1 }, { clip: g, at: 3, param: fx.0.size }] }\n\
             - { name: riser, inst: { type: synth }, fx: [{ type: delay, time: 1, mix: 0.2 }], clips: [{ clip: n, at: 1 }] }\n\
             - { name: arp, inst: { type: synth }, fx: [{ type: delay, time: 0.75, mix: 0.2 }, { type: reverb, size: 0.8, mix: 0.1 }], clips: [{ clip: n, at: 1 }] }\n",
        )
        .unwrap();
        share(&mut s, &ShareDef::STD);
        let names = |t: usize| -> Vec<&str> { s.tracks[t].fx.iter().map(|f| f.name()).collect() };
        assert_eq!(
            (names(0), names(1), names(2), names(3)),
            (vec!["eq"], vec![], vec!["delay"], vec!["delay"])
        );
        let bus = |n: &str| s.buses.iter().find(|b| b.name == n).unwrap();
        assert_eq!(bus(ROOM).sends[0].track, "snare");
        assert_eq!(bus(ROOM).sends[0].amount, 0.14);
        assert_eq!(bus(HALL).sends[0].amount, 0.2);
        // アルペジオはディレイを自前のまま、リバーブだけホールへ
        assert_eq!(bus(HALL).sends[1].track, "arp");
        assert_eq!((bus(ROOM).volume, bus(HALL).volume), ShareDef::STD.ret);
        assert_eq!(bus(ECHO).sends.len(), 1);
        let FxSpec::Delay(e) = &bus(ECHO).fx[0] else {
            panic!()
        };
        assert_eq!((e.time, e.feedback, e.dry), (0.75, 0.3, 0.0));
        // mix → send、size はバスへ (RT60 の比で。0.8 → ホールの 0.6)、eq は名前のまま残る
        let params: Vec<_> = s.tracks[0]
            .clips
            .iter()
            .filter_map(|c| c.param.as_deref())
            .collect();
        assert_eq!(params, ["send.verb_hall", "fx.eq.low"]);
        let lane = &bus(HALL).clips[0];
        assert_eq!(lane.param.as_deref(), Some("fx.reverb.size"));
        assert_eq!(s.clips[&lane.clip].env.as_ref().unwrap().0[0].1, 0.6);
        let lane = &bus(ROOM).clips[0];
        // 部屋: 0.42 (Freeverb の RT60 1.05 秒) が部屋の 0.35 (0.89 秒) に当たり、0 (0.59 秒) は RT60 0.5 秒の 0.2 前後
        let e = &s.clips[&lane.clip].env.as_ref().unwrap().0;
        assert!((0.15..0.25).contains(&e[1].1), "{e:?}");
        s.validate().unwrap();
    }

    /// `pump`: パッドの後ろのダッキングが、深さのオートメーションごとホールの返りにも掛かる (パッドの元の音のダッキングは残る)
    #[test]
    fn pump_ducks_return() {
        let mut s = Draft::from_yaml(
            "title: t\ngenre: pianohouse\nbars: 8\ntempo: [{ at: 1, bpm: 120 }]\nkey: [{ at: 1, root: C, scale: major }]\n\
             clips: { n: { notes: \"1\" }, g: { env: 0=0.2 4=0.5 } }\ntracks:\n\
             - { name: kick, inst: { type: drum, kind: kick }, clips: [{ clip: n, at: 1 }] }\n\
             - { name: pad, inst: { type: synth }, fx: [{ type: reverb, size: 0.8, mix: 0.2 }, { type: duck, source: kick, depth: 0.5, release: 0.9 }], clips: [{ clip: n, at: 1 }, { clip: g, at: 3, param: fx.duck.depth }] }\n",
        )
        .unwrap();
        let d = ShareDef {
            pump: 1.5,
            ..ShareDef::STD
        };
        share(&mut s, &d);
        let b = &s.buses[0];
        assert_eq!((b.name.as_str(), b.sends[0].amount), (HALL, 0.3));
        assert_eq!(b.fx[1], s.tracks[1].fx[0]);
        assert_eq!(b.fx[1].name(), "duck");
        assert_eq!(b.clips, s.tracks[1].clips[1..]);
        s.validate().unwrap();
        // キックを抜いて描く検査: ダッキングと一緒に深さのオートメーションも外れる
        s.tracks.remove(0);
        s.prune_buses();
        assert_eq!((s.buses[0].fx.len(), s.buses[0].clips.len()), (1, 0));
    }

    /// `own` のトラックは、書いた種類だけ自前のまま残る
    #[test]
    fn own_stays() {
        let mut s = Draft::from_yaml(
            "title: t\ngenre: pianohouse\nbars: 8\ntempo: [{ at: 1, bpm: 120 }]\nkey: [{ at: 1, root: C, scale: major }]\n\
             clips: { n: { notes: \"1\" }, g: { env: 0=0.8 4=0 } }\ntracks:\n\
             - { name: vox, inst: { type: synth }, fx: [{ type: delay, time: 0.75, mix: 0.2 }, { type: reverb, size: 0.4, mix: 0.1 }], clips: [{ clip: n, at: 1 }, { clip: g, at: 3, param: fx.reverb.size }] }\n",
        )
        .unwrap();
        let d = ShareDef {
            own: &[("vox", "reverb")],
            ..ShareDef::STD
        };
        share(&mut s, &d);
        let v = &s.tracks[0];
        assert_eq!(v.fx.len(), 1);
        assert_eq!(v.fx[0].name(), "reverb");
        assert_eq!(v.clips[1].param.as_deref(), Some("fx.reverb.size"));
        let buses: Vec<&str> = s.buses.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(buses, [ECHO]);
        s.validate().unwrap();
    }
}
