//! イントロとアウトロの型。DJ のミックスに合わせ、イントロは 1 小節目から、アウトロは前半の間は
//! キックで拍を出し続ける (ビートの無い型も、キックを抜くのは最後の 2 小節だけ)。根拠は docs/endings.md

use super::{Builder, Family, Plan, REST, Rng, Sec};
use crate::GenreDef;

/// アウトロの後ろの終わりの小節数 (どのセクションにも入れない)。アウトロ (8 / 16 小節) は最後の小節まで拍を刻み、
/// 終わりの合図 (キック・クラッシュ・和音・ベースの 1 発) はアウトロが終わった次の小節の頭 (4 小節の塊の頭) に置いて、
/// 残りはその余韻にする。長さは合図が消えるのに要る 2 小節 (2 小節目の終わりで約 -55 dBFS。3・4 小節目はほぼ無音で、
/// 曲全体の音量の平均を薄めるだけだった。docs/endings.md 4.1)。曲全体は 4 の倍数 + 2 小節
pub const TAIL: u32 = 2;

/// アウトロの型
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutroKind {
    /// パートを順に抜き、パッドのフィルタを閉じていく (従来の型)
    Strip,
    /// 全パートを残したまま、後半でベース・コード・パッドのローパスを閉じる
    FilterClose,
    /// ドラムだけを残す (DJ ツール型。ベースは前半まで)
    BeatOnly,
    /// 主題の断片 (モチーフ) を前半で鳴らし、最後の音をディレイで投げる (エコースロー)
    Motif,
    /// 最後から 2 小節目を IV-V のキメ (3+3+2 の全員の打撃) にして、最後の小節の I で終止する
    Cadence,
    /// キックを最後の 2 小節で抜き、パッドとリバーブの残響で終える (アンビエント)
    Ambient,
    /// 後半をハーフタイム (キック 1 拍目・スネア 3 拍目・ベースは全音符) にして減速して聞かせる
    HalfTime,
}

impl OutroKind {
    pub fn label(self) -> &'static str {
        match self {
            OutroKind::Strip => "strip",
            OutroKind::FilterClose => "filter close",
            OutroKind::BeatOnly => "beat only",
            OutroKind::Motif => "motif + echo",
            OutroKind::Cadence => "cadence kime",
            OutroKind::Ambient => "ambient",
            OutroKind::HalfTime => "half time",
        }
    }
}

/// イントロの型 (どれも 1 小節目 (セットアップ) からキックとハットを鳴らす。ベースはセットアップから続けて
/// イントロの頭から鳴らす)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntroKind {
    /// ドラム・ベースとパッドで始め、パッドのフィルタを開く (従来の型)
    Standard,
    /// 前半はドラム (パーカッション入り) とベース、後半でパッドを入れる (アウトロの逆回し)
    DrumsFirst,
    /// ベースとパッドのローパスを開く (ベースはセットアップから閉じたまま鳴らす)
    FilterOpen,
    /// 従来の型に、後半で主題の断片を予告する
    Teaser,
}

impl IntroKind {
    pub fn label(self) -> &'static str {
        match self {
            IntroKind::Standard => "standard",
            IntroKind::DrumsFirst => "drums first",
            IntroKind::FilterOpen => "filter open",
            IntroKind::Teaser => "teaser",
        }
    }
}

/// 曲ごとにイントロとアウトロの型を選ぶ
pub fn pick(rng: &mut Rng, g: &'static GenreDef) -> (IntroKind, OutroKind) {
    let d = &g.form;
    let intro = *rng.weighted(d.intros);
    let outro = *rng.weighted(d.outros);
    (intro, outro)
}

/// セットアップ (曲頭の 8 小節) の中身 (`GenreDef::setup`。docs/form_per_genre.md 0 章の決定 1)。長さと位置は変えない
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetupDef {
    /// 後半 4 小節に、フィルタを閉じた薄いパッド (前の曲の余韻・重なりの多い前半は避ける)
    pub pad: bool,
    /// ベースを 1 小節目から薄く (3 割の音量から上げる `SetupBass::Swell`。余韻の残る繋ぎは今どおり後半から)
    pub bass: bool,
}

impl SetupDef {
    pub const DRUMS: SetupDef = SetupDef {
        pad: false,
        bass: false,
    };
}

/// セットアップのパッド (`SetupDef::pad`)。チップチューンはパッドが無いので、後半 4 小節に矩形波のアルペジオ。
/// キックを鳴らさないセットアップ (`GenreDef::setup_follow`) は頭から (ドラムの代わりの導入)
pub fn setup_pad(b: &mut Builder, p: &Plan) {
    let s = &p.secs[0];
    if !p.genre.setup.pad {
        return;
    }
    // セットアップを省いた曲 (`form::Trick::Setup`): チップチューンはイントロ (ドラムと三角波のベース) の後半に同じアルペジオ
    // (主題の前に和音を予告する。セットアップの後半にあったもの)
    if s.part != super::Part::Setup {
        if p.genre.family == Family::Chip && s.part == super::Part::Intro {
            let a = s.at + s.bars / 2;
            b.put("arp", p.kit.arp, a, s.end() - a);
        }
        return;
    }
    let a = if super::form::setup_cuts(p, super::form::Role::Kick) {
        s.at
    } else {
        s.at + s.bars / 2
    };
    if p.genre.family == Family::Chip {
        b.put("arp", p.kit.arp, a, s.end() - a);
        return;
    }
    let pad = if p.genre.arrange.house { "pad7" } else { "pad" };
    b.put("pad", pad, a, s.end() - a);
    b.hold("pad", "filter.cutoff", a, 400.0);
}

/// セットアップのベースの入り方
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupBass {
    /// 1 小節目から
    Head,
    /// 後半 4 小節から (前の曲の余韻が残る繋ぎではこれだけ。余韻の 2 小節と重ならない)
    Half,
    /// 1 小節目から、音量を 3 割から 8 小節かけて上げる
    Swell,
}

/// セットアップのベースの入り方を選ぶ。`tail` (前の曲の余韻が頭に重なる繋ぎ) なら後半からだけ
pub fn pick_setup_bass(rng: &mut Rng, tail: bool) -> SetupBass {
    if tail {
        return SetupBass::Half;
    }
    *rng.weighted(&[
        (SetupBass::Head, 0.4),
        (SetupBass::Half, 0.3),
        (SetupBass::Swell, 0.3),
    ])
}

/// ベースのパターンを主音とオクターブだけにする (リズム・強弱・スライドはそのまま。オクターブ上 (8 以上) は 8、
/// それ以外の度数は 1)
fn tonic_only(text: &str) -> String {
    let tok = |t: &str| {
        let d = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
        let Ok(deg) = t[..d].parse::<u32>() else {
            return t.to_string();
        };
        let rest = t[d..].trim_start_matches([',', '\'']);
        format!("{}{rest}", if deg >= 8 { 8 } else { 1 })
    };
    text.split_whitespace()
        .map(tok)
        .collect::<Vec<_>>()
        .join(" ")
}

/// セットアップのベース (次のセクションのベースの前触れ)。各セクションを置いた後に呼ぶ。
/// パターンは次のセクションの頭のベース (イントロは 8 分裏、チップチューンは 8 分のオクターブ) を根音とオクターブだけに
/// したもの。セットアップのコードは続くセクションの進行を小節ごとに写してあるので (plan。docs/structure.md 3.15)、
/// `follow: root` でイントロの進行の根音をなぞる (リズムはセットアップの簡素なまま)。同じトラック・同じ音域。
/// 写した進行が 1 つの根音のままのとき (イントロが 1 和音のヴァンプなど) だけ、4 小節ごとの最後の小節 (4・8 小節目。
/// 後半から入る型は 8 小節目だけ) を、続く区間のベースに実際に出てくる 2 つ目の音
/// (次のセクションの頭から 16 小節のコードのルートで、主音と違う最初のもの。同じ高さ) にして動きを予告する。
/// 次のセクションの最初のコードのルートが違えば、最後の小節の最後の 8 分にスケール上の 1 音下からのアプローチを置く。
/// 2 つ目の音とアプローチは、重ねる繋ぎで前の曲の重なる小節と半音でぶつかるなら使わない。
/// フィルタを開くイントロの前は、イントロの頭と同じ閉じたフィルタ (150 Hz) で鳴らし、そのままイントロで開く
pub fn setup_bass(b: &mut Builder, p: &Plan) {
    use super::rhythm::{BASS, approach, next_root, root_degree};
    use crate::score::{Follow, Placement, Pos};
    let s = &p.secs[0];
    // セットアップを省いた曲 (`form::Trick::Setup`)
    if s.part != super::Part::Setup {
        return;
    }
    let track = if p.genre.family == Family::Chip {
        "tri"
    } else {
        "bass"
    };
    let next = p.secs.get(1);
    let head = next.and_then(|x| {
        let t = b.tracks.iter().find(|t| t.name == track)?;
        let pl = t
            .clips
            .iter()
            .find(|c| c.param.is_none() && c.at == Pos::bar(x.at))?;
        Some(pl.clip.trim_end_matches("_f").to_string())
    });
    // 次のセクションの頭にベースが無いとき (今の型には無い) は従来のジャンルの定番
    let fallback = p.genre.rhythm.setup_bass;
    // 次のセクションの頭が `BASS` の表に無い、ジャンルが曲ごとに作るパターン (acid house の 303 のライン) なら、その clip を
    // 最初の 1 小節を主音とオクターブだけにする (セットアップは 1 小節の型で置く。スライドは外す: 同じ高さに揃えると
    // タイで 1 音に繋がる。4 小節版の型は無い)。表のパターンを使うジャンルは今までどおり
    let own = head
        .as_deref()
        .filter(|h| BASS.iter().all(|x| x.0 != *h))
        .and_then(|h| {
            let seq = b.clips.get(h)?.notes.as_ref()?;
            let mut t = 0.0;
            let bar: Vec<_> = seq
                .0
                .iter()
                .filter(|x| !matches!(x, crate::score::Token::Bar))
                .take_while(|x| {
                    let start = t;
                    t += match x {
                        crate::score::Token::Note { dur, .. }
                        | crate::score::Token::Rest { dur } => *dur,
                        crate::score::Token::Bar => 0.0,
                    };
                    start < 4.0 - 1e-9
                })
                .cloned()
                .collect();
            Some((h.to_string(), crate::score::NoteSeq(bar).to_string()))
        });
    let (pat, text, fill) = match &own {
        Some((h, t)) => (h.as_str(), tonic_only(t).replace('~', ""), None),
        None => {
            let &(pat, text, _, fill) = BASS
                .iter()
                .find(|x| Some(x.0) == head.as_deref())
                .or_else(|| BASS.iter().find(|x| x.0 == fallback))
                .unwrap();
            (pat, tonic_only(text), fill)
        }
    };
    let clip = b.notes(&format!("{pat}_setup"), &text);
    let (n, last) = (s.bars, s.end() - 1);
    let a = match p.setup_bass {
        SetupBass::Half => s.at + n / 2,
        _ => s.at,
    };
    // 度数 t の音が重ねる繋ぎの前の曲の `bar` 小節目に重なる音と半音でぶつからないか
    let clear = |t: i32, bar: u32| {
        let pc = (p.root + p.scale.semis(t - 1)).rem_euclid(12);
        super::rubs(p.setup_avoid[(bar - s.at) as usize], 1 << pc) == 0
    };
    // 2 つ目の音を鳴らす小節 (4 小節ごとの最後の小節で、ベースが鳴っているもの)
    let x_bars: Vec<u32> = (s.at + 3..s.end()).step_by(4).filter(|&x| x >= a).collect();
    // 2 つ目の音: 次のセクションの頭から 16 小節のコードのルート (度数, 小節, 小節内の位置) のうち、セットアップの音と違う
    // 最初のもので、鳴らす小節で前の曲とぶつからないもの
    let own = root_degree(&p.chords[s.at as usize - 1]);
    // セットアップの和音は続くセクションの進行を写してある (plan)。根音が動くならベースはそれをなぞるので 2 つ目の音は置かない
    let moves = p.chords[s.at as usize - 1..s.end() as usize - 1]
        .iter()
        .flat_map(|b| b.split_whitespace())
        .any(|c| root_degree(c) != own);
    let second = next.filter(|_| !moves).and_then(|x| {
        let from = x.at as usize - 1;
        (from..(from + 16).min(p.chords.len()))
            .flat_map(|i| {
                p.chords[i]
                    .split_whitespace()
                    .enumerate()
                    .map(move |(k, c)| (root_degree(c), i, k))
            })
            .filter_map(|(t, i, k)| Some((t?, i, k)))
            .find(|&(t, _, _)| Some(t) != own && x_bars.iter().all(|&bar| clear(t, bar)))
    });
    // アプローチの音 (次のルートのスケール上の 1 音下)
    let appr = next
        .and_then(|_| next_root(p, last))
        .filter(|&t| clear(t - 1, last));
    let fclip = appr.map(|_| {
        // 最後の 8 分を空けた版 (無いパターンは付点 2 分)
        let f = tonic_only(fill.unwrap_or("1:2. .:4"));
        b.notes(&format!("{pat}_setup_f"), &f)
    });
    let (follow, octave) = b.defaults.get(track).copied().unwrap_or_default();
    let special =
        |bar: u32| (second.is_some() && x_bars.contains(&bar)) || (bar == last && fclip.is_some());
    let mut bar = a;
    while bar < s.end() {
        if !special(bar) {
            let k = (bar..s.end()).take_while(|&x| !special(x)).count() as u32;
            b.put(track, &clip, bar, k);
            bar += k;
            continue;
        }
        let c = match &fclip {
            Some(f) if bar == last => f.clone(),
            _ => clip.clone(),
        };
        match second {
            // 続く区間で鳴る高さ (そのコードのルート位置のオクターブ) で、度数 t へ移す
            Some((t, i, k)) if x_bars.contains(&bar) => b.place(
                track,
                Placement {
                    clip: c,
                    at: Pos::bar(bar),
                    loops: 1,
                    transpose: t - 1,
                    octave: octave + p.bass_oct_at(i, k),
                    follow: Follow::None,
                    param: None,
                    ahead: 0.0,
                },
            ),
            _ => b.place(
                track,
                Placement {
                    clip: c,
                    at: Pos::bar(bar),
                    loops: 1,
                    transpose: 0,
                    octave,
                    follow,
                    param: None,
                    ahead: 0.0,
                },
            ),
        }
        bar += 1;
    }
    if let Some(t) = appr {
        approach(b, p, track, last, Some(t));
    }
    if p.setup_bass == SetupBass::Swell && b.has(track) {
        b.ramp(track, "volume", s.at, n, REST * 0.3, REST, false);
        b.hold(track, "volume", s.end(), REST);
    }
    // イントロの FilterOpen は頭の 150 Hz から開くので、セットアップも 150 Hz に揃える (次のオートメーションの点も 150 Hz なので保たれる)
    if p.intro == IntroKind::FilterOpen
        && p.genre.family != Family::Chip
        && next.is_some_and(|x| x.part == super::Part::Intro)
    {
        b.hold(track, "filter.cutoff", s.at, 150.0);
    }
}

/// ダンス系のセットアップ (曲頭の 8 小節、DJ のミックスイン用): 打楽器と、続くセクションの進行の根音をなぞる簡素なベース ([`setup_bass`])。和声とメロディは鳴らさない。
/// キックとハットは 1 小節目から、後半でオープンハット (とバックビート) を足す。ドラムから始める型はパーカッションも
pub fn dance_setup(b: &mut Builder, p: &Plan, s: &Sec, backbeat: &str) {
    let (a, n) = (s.at, s.bars);
    let half = n / 2;
    b.put("kick", "four", a, n);
    b.put("hat", "eighths", a, n);
    b.put("ohat", "offbeat", a + half, n - half);
    match p.intro {
        IntroKind::DrumsFirst => b.put("perc", p.kit.perc, a, n),
        // 続く行の `plays` がバックビートを抜くなら置かない (次の頭で消えて聞こえる。tech-house の型 2)
        IntroKind::FilterOpen
            if p.genre.arrange.intro_backbeat
                && super::form::plays_of(p, &p.secs[1])
                    .is_none_or(|x| x.contains(&super::form::Role::Clap)) =>
        {
            b.put(backbeat, "backbeat", a + half, n - half)
        }
        _ => {}
    }
}

/// チップチューンのセットアップ: キック (主題の型)・裏のハット、後半にスネア (三角波のベースは [`setup_bass`])
pub fn chip_setup(b: &mut Builder, s: &Sec, kick: &str) {
    let (a, n) = (s.at, s.bars);
    let half = n / 2;
    b.put("kick", kick, a, n);
    b.put("hat", "offbeat", a, n);
    b.put("snare", "backbeat", a + half, n - half);
}

/// ダンス系のイントロ (セットアップの後、曲としての導入。ドラムは最初から揃っている)
pub fn dance_intro(b: &mut Builder, p: &Plan, s: &Sec, backbeat: &str, pad: &str) {
    let (a, n) = (s.at, s.bars);
    let bass = super::rhythm::intro_bass(p);
    let half = n / 2;
    b.put("kick", "four", a, n);
    b.put("hat", "eighths", a, n);
    b.put("ohat", "offbeat", a, n);
    if p.genre.arrange.intro_backbeat {
        b.put(backbeat, "backbeat", a, n);
    }
    match p.intro {
        IntroKind::Standard | IntroKind::Teaser => {
            // セットアップから続くので頭から (途中で抜いて入れ直すと途切れて聞こえる)
            b.put("bass", bass, a, n);
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 300.0, 2500.0);
        }
        IntroKind::DrumsFirst => {
            b.put("perc", p.kit.perc, a, n);
            b.put("bass", bass, a, n);
            // セットアップの後半にパッドが鳴るジャンルは、閉じたまま頭から続ける (途中で抜いて入れ直すと途切れて聞こえる)
            let pa = if p.genre.setup.pad { a } else { a + half };
            b.put("pad", pad, pa, s.end() - pa);
            b.sweep("pad", "filter.cutoff", a + half, n - half, 300.0, 2500.0);
        }
        IntroKind::FilterOpen => {
            b.put("bass", bass, a, n);
            b.sweep("bass", "filter.cutoff", a, n, 150.0, REST);
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 200.0, 2500.0);
        }
    }
}

/// ダンス系のアウトロ。前半はキック・ハット・ベースで拍を保つ
pub fn dance_outro(b: &mut Builder, p: &Plan, s: &Sec, backbeat: &str, pad: &str) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    // 終わりの合図はアウトロの次の小節 (終わりの [`TAIL`] 小節の頭) の 1 発だけにして、残りは余韻
    let (half, last) = (n / 2, e);
    let final_hit = |b: &mut Builder, pad_hit: bool| {
        b.put("kick", "hit", last, 1);
        b.put("crash", "hit", last, 1);
        if pad_hit {
            b.put("pad", "chord_hit", last, 1);
        }
        b.put("bass", "bass_hit", last, 1);
    };
    match p.outro {
        OutroKind::Strip | OutroKind::Motif => {
            b.put("kick", "four", a, n);
            b.put("hat", "eighths", a, n);
            b.put("ohat", "offbeat", a, half);
            b.put(backbeat, "backbeat", a, half);
            b.put("bass", k.bass, a, half);
            b.put("bass", "bass_off", a + half, half);
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 3000.0, 400.0);
            if p.outro == OutroKind::Motif {
                // 主題の断片の最後の小節でリードのディレイを深くして投げる
                let env = b.env("delay_throw", "0=-1 2=-1 2=0.5 4=0.5", false);
                b.auto("lead", &env, a + half - 1, "fx.delay.mix");
            }
            final_hit(b, true);
        }
        OutroKind::FilterClose => {
            b.put("kick", "four", a, n);
            b.put("hat", "eighths", a, n);
            b.put("ohat", "offbeat", a, n);
            b.put(backbeat, "backbeat", a, n);
            b.put("bass", k.bass, a, n);
            b.put("pad", pad, a, n);
            b.put("chords", k.chords, a, half);
            b.sweep("bass", "filter.cutoff", a + half, half, REST, 150.0);
            b.sweep("pad", "filter.cutoff", a, n, 3000.0, 250.0);
            final_hit(b, true);
        }
        OutroKind::BeatOnly => {
            b.put("kick", "four", a, n);
            b.put("hat", "sixteenths", a, half);
            b.put("hat", "eighths", a + half, half);
            b.put("ohat", "offbeat", a, n);
            b.put(backbeat, "backbeat", a, n);
            b.put("perc", k.perc, a, n);
            b.put("bass", k.bass, a, half);
            b.put("kick", "hit", last, 1);
            b.put("crash", "hit", last, 1);
        }
        OutroKind::Cadence => {
            // キメはアウトロの最後の小節、I の終止は次の小節の頭 (終わりの合図)
            let kime = e - 1;
            b.put("kick", "four", a, n - 1);
            b.put("hat", "eighths", a, n - 1);
            b.put("ohat", "offbeat", a, half);
            b.put(backbeat, "backbeat", a, n - 1);
            b.put("bass", k.bass, a, n - 1);
            b.put("pad", pad, a, n - 1);
            b.put("chords", k.chords, a + half, half - 1);
            // 3+3+2 のキメ (全員で同じリズム)。コードは plan が IV-V (短調は iv-V) にしてある
            b.put("kick", "kime", kime, 1);
            b.put("crash", "kime", kime, 1);
            b.put("bass", "bass_kime", kime, 1);
            b.put("pad", "chord_kime", kime, 1);
            final_hit(b, true);
        }
        OutroKind::Ambient => {
            // キックは最後の 2 小節で抜く (それまでは拍を保つ)
            b.put("kick", "four", a, n - 2);
            b.put("hat", "eighths", a, half);
            b.put(backbeat, "backbeat", a, half);
            b.put("bass", k.bass, a, half);
            b.put("bass", "bass_sus", a + half, half - 2);
            b.put("pad", pad, a, n);
            if b.has("pad2") {
                b.put("pad2", "pad", a + half, half);
            }
            b.ramp("pad", "fx.reverb.mix", a + half, half, REST, 0.6, false);
            b.sweep("pad", "filter.cutoff", a, n, 3000.0, 900.0);
            // 終わりの合図はクラッシュと和音だけ (キックは鳴らさない)
            b.put("crash", "hit", last, 1);
            b.put("pad", "chord_hit", last, 1);
        }
        OutroKind::HalfTime => {
            b.put("kick", "four", a, half);
            b.put("hat", "eighths", a, half);
            b.put(backbeat, "backbeat", a, half);
            b.put("bass", k.bass, a, half);
            // 後半: キック 1 拍目・スネア 3 拍目・ベースは全音符 (音価を長くして減速して聞かせる)
            b.put("kick", "downbeat", a + half, half);
            b.put("snare", "on3", a + half, half);
            b.put("ohat", "offbeat", a + half, half);
            b.put("bass", "bass_sus", a + half, half);
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 3000.0, 600.0);
            final_hit(b, true);
        }
    }
}

/// チップチューンのアウトロ
pub fn chip_outro(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    // 終わりの合図はアウトロの次の小節の頭 (ダンス系と同じ)
    let (half, last) = (n / 2, e);
    match p.outro {
        OutroKind::Cadence => {
            b.put("kick", "four", a, n - 1);
            b.put("hat", "offbeat", a, n - 1);
            b.put("snare", "backbeat", a, n - 1);
            b.put("tri", k.bass, a, n - 1);
            b.put("arp", k.arp, a, half);
            b.put("kick", "kime", e - 1, 1);
            b.put("snare", "kime", e - 1, 1);
            b.put("tri", "bass_kime", e - 1, 1);
            b.put("arp", "chord_kime", e - 1, 1);
        }
        OutroKind::HalfTime => {
            b.put("kick", "four", a, half);
            b.put("hat", "offbeat", a, n);
            b.put("snare", "backbeat", a, half);
            b.put("tri", k.bass, a, half);
            b.put("arp", k.arp, a, half);
            b.put("kick", "downbeat", a + half, half);
            b.put("snare", "on3", a + half, half);
            b.put("tri", "tri_half", a + half, half);
        }
        _ => {
            b.put("kick", "four", a, n);
            b.put("hat", "offbeat", a, n);
            b.put("snare", "backbeat", a, half);
            b.put("tri", k.bass, a, half);
            b.put("arp", k.arp, a, half);
        }
    }
    b.put("kick", "hit", last, 1);
    b.put("crash", "hit", last, 1);
    b.put("arp", "chord_hit", last, 1);
    b.put("tri", "bass_hit", last, 1);
}
