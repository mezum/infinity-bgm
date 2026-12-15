//! データのジャンル (docs/plugins.md 4.1.20): 探索先の `plugins/{作者}/{プラグイン}/*.yaml` の `genres:`。
//!
//! ファイルの場所・大きさ・名前の規則は段 3 のプリセット・キットと同じ (ibgm-core の `plugins` が読んで中身を渡す)。
//! ここでは中身を `GenreDef` にし、範囲・重み・名前の参照・系統ごとの必須を検査し、試し作曲 (パニックしないこと・
//! 同じ seed で同じ譜面) を通ったものだけを登録簿に足す。外れたジャンルは読まず、`ファイル:行: 内容` のエラーにする

use super::{BUILTIN, GenreDef, GenreId, REGISTRY, builtin};
use crate::compose::form::FormDef;
use crate::compose::harmony::{HarmonyDef, Lift};
use crate::compose::rhythm::RhythmDef;
use crate::compose::sound::SoundDef;
use crate::compose::transition::TransitionDef;
use crate::compose::{ArrangeDef, Family, Options, ProgDef};
use crate::score::Scale;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// 1 ファイルのジャンルの数の上限
const MAX_GENRES: usize = 16;
/// YAML の入れ子の深さの上限 (プリセット・キットと同じ)
const MAX_DEPTH: usize = 16;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GenreFile {
    format: u32,
    // プリセット・キットは ibgm-core が読む
    #[serde(default)]
    #[allow(dead_code)]
    presets: serde::de::IgnoredAny,
    #[serde(default)]
    #[allow(dead_code)]
    kits: serde::de::IgnoredAny,
    #[serde(default)]
    genres: BTreeMap<String, serde_saphyr::Spanned<GenreYaml>>,
}

/// 1 ジャンル。項目は `GenreDef` と同じ (フックは書けない。全部 None = 系統の既定)
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GenreYaml {
    label: String,
    /// GUI の系統 (省略は「その他」)
    #[serde(default)]
    group: super::Group,
    family: Family,
    bpm: (f64, f64),
    #[serde(deserialize_with = "crate::compose::leak::de")]
    scales: &'static [(Scale, f64)],
    #[serde(deserialize_with = "crate::compose::leak::de")]
    mood_scales: &'static [Scale],
    master_volume: f32,
    #[serde(deserialize_with = "crate::compose::leak::de")]
    themes: &'static [(&'static str, f64)],
    feel_energy: f64,
    /// 主題の作り方 (語法と終止): 組み込みのジャンルの名前で借りる
    theme: String,
    form: FormDef,
    rhythm: RhythmDef,
    harmony: HarmonyDef,
    progs: Progs,
    sound: SoundDef,
    arrange: ArrangeDef,
    transition: TransitionDef,
}

/// 進行の表: 組み込みのジャンルの名前で借りるか、表を書く
#[derive(Deserialize)]
#[serde(untagged)]
enum Progs {
    Name(String),
    Table(ProgDef),
}

static ERRORS: OnceLock<Vec<String>> = OnceLock::new();

/// ibgm-core の `plugins::load` の後、作曲 (登録簿を引くもの) の前に 1 回呼ぶ。読めなかったジャンルのエラーを返す
/// (起動は続ける)。2 回目以降は何もしない
pub fn load_genres() -> &'static [String] {
    ERRORS.get_or_init(|| {
        let mut errors = vec![];
        let mut defs = vec![];
        for (prefix, file, text) in ibgm_core::plugins::genre_files() {
            defs.extend(parse(text, file, prefix, &mut errors));
        }
        let defs = dedup(defs, &mut errors);
        let defs: Vec<GenreDef> = defs
            .into_iter()
            .filter_map(|(d, at)| match trial(d) {
                Ok(()) => Some(d.clone()),
                Err(e) => {
                    errors.push(format!("{at}: ジャンル '{}': {e}", d.id.as_str()));
                    None
                }
            })
            .collect();
        if !defs.is_empty() {
            let mut all: Vec<GenreDef> = BUILTIN.into();
            all.extend(defs);
            if REGISTRY.set(all).is_err() {
                errors.push("データのジャンルは作曲の前に読んでください (読みません)".into());
            }
        }
        errors
    })
}

/// 起動時に読めなかったジャンルのエラー (未読込なら空)
pub fn genre_errors() -> &'static [String] {
    ERRORS.get().map_or(&[], Vec::as_slice)
}

/// 名前か種の塩が重なったものは全部外す (読む順で結果が変わらないように)
fn dedup(
    v: Vec<(&'static GenreDef, String)>,
    errors: &mut Vec<String>,
) -> Vec<(&'static GenreDef, String)> {
    let clash = |a: &GenreDef, b: &GenreDef| a.id == b.id || a.seed_salt == b.seed_salt;
    let bad: Vec<bool> = v
        .iter()
        .enumerate()
        .map(|(i, x)| v.iter().enumerate().any(|(j, y)| i != j && clash(x.0, y.0)))
        .collect();
    let mut out = vec![];
    for ((d, at), b) in v.into_iter().zip(bad) {
        if b {
            errors.push(format!(
                "{at}: ジャンル '{}' が他のファイルのジャンルと名前 (か種の塩) で重なります (どれも使いません)",
                d.id.as_str()
            ));
        } else {
            out.push((d, at));
        }
    }
    out
}

/// 種の塩: 名前の FNV-1a (64 bit) に最上位のビットを立てたもの (組み込みは 1〜11 なので重ならない)
fn salt(name: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h | 1 << 63
}

/// 1 ファイルを読む。外れたジャンルはエラーに足して読み飛ばす。(ジャンル, `ファイル:行`) を返す
pub(crate) fn parse(
    text: &str,
    file: &str,
    prefix: &str,
    errors: &mut Vec<String>,
) -> Vec<(&'static GenreDef, String)> {
    // 非有限の値は YAML では .nan・.inf (大文字小文字・符号違い) としか書けない
    let low = text.to_ascii_lowercase();
    if low.contains(".nan") || low.contains(".inf") {
        errors.push(format!("{file}: NaN・無限大は書けません"));
        return vec![];
    }
    let mut opts = serde_saphyr::Options::default();
    if let Some(b) = opts.budget.as_mut() {
        b.max_depth = MAX_DEPTH;
    }
    let f: GenreFile = match serde_saphyr::from_str_with_options(text, opts) {
        Ok(f) => f,
        Err(e) => {
            let line = e
                .location()
                .map_or(String::new(), |l| format!("{}:", l.line()));
            let msg = e.to_string();
            errors.push(format!(
                "{file}:{line} {}",
                msg.lines().next().unwrap_or("")
            ));
            return vec![];
        }
    };
    if f.format != 1 {
        errors.push(format!(
            "{file}: format {} は読めません (format: 1 のみ)",
            f.format
        ));
        return vec![];
    }
    if f.genres.len() > MAX_GENRES {
        errors.push(format!("{file}: ジャンルは {MAX_GENRES} 個までです"));
        return vec![];
    }
    let mut out = vec![];
    for (name, y) in f.genres {
        let at = format!("{file}:{}", y.defined.line());
        // 名前の形 (接頭辞・使える文字) は ibgm-core が検査済み。ここではテストのために同じ接頭辞だけ見る
        if !name.starts_with(prefix) {
            errors.push(format!(
                "{at}: ジャンル '{name}' の名前は `{prefix}名前` にしてください"
            ));
            continue;
        }
        match build(&name, y.value).and_then(|d| check(d).map(|()| d)) {
            Ok(d) => out.push((d, at)),
            Err(e) => errors.push(format!("{at}: ジャンル '{name}': {e}")),
        }
    }
    out
}

fn build(name: &str, y: GenreYaml) -> Result<&'static GenreDef, String> {
    let borrow = |n: &str, what: &str| {
        builtin(n).ok_or_else(|| format!("{what}: 組み込みのジャンル '{n}' がありません"))
    };
    let theme = borrow(&y.theme, "theme")?.theme;
    let progs = match y.progs {
        Progs::Name(n) => borrow(&n, "progs")?.progs,
        Progs::Table(t) => t,
    };
    let name: &'static str = Box::leak(name.into());
    let label: &'static str = Box::leak(y.label.chars().take(64).collect::<String>().into());
    Ok(Box::leak(Box::new(GenreDef {
        id: GenreId::new(name),
        label,
        aliases: &[],
        genre: None,
        group: y.group,
        seed_salt: salt(name),
        bpm: y.bpm,
        family: y.family,
        scales: y.scales,
        mood_scales: y.mood_scales,
        master_volume: y.master_volume,
        themes: y.themes,
        feel_energy: y.feel_energy,
        theme,
        form: y.form,
        rhythm: y.rhythm,
        harmony: y.harmony,
        progs,
        sound: y.sound,
        arrange: y.arrange,
        transition: y.transition,
        ..GenreDef::DEFAULT
    })))
}

/// 値の検査 (組み込みのジャンルも通ること。テスト `data_genre_rules`)
pub(crate) fn check(d: &GenreDef) -> Result<(), String> {
    let mut e: Vec<String> = vec![];
    let mut prob = |n: &str, x: f64| {
        if !(0.0..=1.0).contains(&x) {
            e.push(format!("{n} は 0〜1 にしてください ({x})"));
        }
    };
    let f = &d.form;
    let (r, h, s, t) = (&d.rhythm, &d.harmony, &d.sound, &d.transition);
    prob("form.gap", f.gap);
    for (n, x) in [
        ("form.intro", f.intro.0),
        ("form.intro", f.intro.1),
        ("form.intro", f.intro.2),
    ] {
        prob(n, x);
    }
    if let Some(df) = &f.dance {
        for (n, x) in [
            ("verse16", df.verse16),
            ("build16", df.build16),
            ("fake", df.fake),
            ("double", df.double),
            ("tail_verse", df.tail_verse),
            ("outro16", df.outro16),
            ("quiet", df.quiet),
        ] {
            prob(&format!("form.dance.{n}"), x);
        }
    }
    prob("rhythm.fill", r.fill);
    for (n, x) in [
        ("dim", h.dim),
        ("sus", h.sus),
        ("hook_colors", h.hook_colors),
        ("away", h.away),
    ] {
        prob(&format!("harmony.{n}"), x);
    }
    if let Lift::Chance(x) = h.lift {
        prob("harmony.lift", x);
    }
    if let Some(i) = &h.inversion {
        prob("harmony.inversion.p", i.p);
    }
    if let Some(c) = s.classic {
        prob("sound.classic.pad2", c.pad2);
        prob("sound.classic.pump", c.pump as f64);
    }
    for (n, x) in [
        ("orch_fill", t.orch_fill),
        ("rev_crash", t.rev_crash),
        ("rev_kick", t.rev_kick),
        ("impact", t.impact.0),
        ("impact", t.impact.1),
        ("chimes", t.chimes.0),
        ("chimes", t.chimes.1),
    ] {
        prob(&format!("transition.{n}"), x);
    }
    // テンポ・音量
    let (lo, hi) = d.bpm;
    if !(60.0..=200.0).contains(&lo) || !(60.0..=200.0).contains(&hi) || hi - lo < 2.0 {
        e.push(format!(
            "bpm は 60〜200 で、幅 2 以上にしてください ({lo}, {hi})"
        ));
    }
    let m = &s.drum_mix;
    let vols = [
        ("master_volume", d.master_volume),
        ("drum_mix.kick", m.kick),
        ("drum_mix.hat_vol", m.hat_vol),
        ("drum_mix.ohat_vol", m.ohat_vol),
    ];
    let tracks = s.classic.map_or(vec![], |c| {
        vec![
            ("classic.lead2", c.lead2.1),
            ("classic.keys", c.keys.1),
            ("classic.vox", c.vox.1),
        ]
    });
    for (n, v) in vols.into_iter().chain(tracks) {
        if !(0.0..=4.0).contains(&v) {
            e.push(format!("{n} は 0〜4 にしてください ({v})"));
        }
    }
    // 重みの表: 空でなく、重みは 0 以上で合計が 0 より大きい
    let mut weights = |n: &str, w: Vec<f64>| {
        if w.iter().any(|&x| x < 0.0) || w.iter().sum::<f64>() <= 0.0 {
            e.push(format!(
                "{n} の重みは 0 以上で、合計を 0 より大きくしてください"
            ));
        }
    };
    fn ws<T>(x: &[(T, f64)]) -> Vec<f64> {
        x.iter().map(|x| x.1).collect()
    }
    weights("scales", ws(d.scales));
    weights("form.gap_fills", ws(f.gap_fills));
    weights("form.intros", ws(f.intros));
    weights("form.outros", ws(f.outros));
    if let Some(df) = &f.dance {
        weights("form.dance.arcs", ws(df.arcs));
        weights("form.dance.valleys", ws(df.valleys));
    }
    weights("rhythm.accents", ws(r.accents));
    weights("rhythm.intro_bass", ws(r.intro_bass));
    weights("harmony.colors", ws(h.colors));
    weights("harmony.builds", ws(h.builds));
    weights("transition.long_rev", ws(t.long_rev));
    // 空でよい表 (曲名のテーマは既定の重み、サビの和声リズムの型は変えない)
    for (n, w) in [
        ("themes", ws(d.themes)),
        ("harmony.hook_shapes", ws(h.hook_shapes)),
    ] {
        if !w.is_empty() {
            weights(n, w);
        }
    }
    // 乱数で 1 つ選ぶ表は空にできない
    let mut nonempty = |n: &str, len: usize| {
        if len == 0 {
            e.push(format!("{n} を空にはできません"));
        }
    };
    nonempty("mood_scales", d.mood_scales.len());
    nonempty("harmony.lift_semis", h.lift_semis.len());
    nonempty("rhythm.bass", r.bass.len());
    nonempty("rhythm.sparse", r.sparse.len());
    nonempty("rhythm.chords", r.chords.len());
    nonempty("rhythm.arp", r.arp.len());
    nonempty("rhythm.perc", r.perc.len());
    let ch = &s.chains;
    for (n, l) in [
        ("lead_motions", ch.lead_motions.len()),
        ("pad_motions", ch.pad_motions.len()),
        ("chord_motions", ch.chord_motions.len()),
        ("chord_echoes", ch.chord_echoes.len()),
        ("pad_textures", ch.pad_textures.len()),
        ("textures", ch.textures.len()),
    ] {
        nonempty(&format!("sound.chains.{n}"), l);
    }
    if let Some(c) = s.classic {
        for (n, l) in [
            ("lead", c.lead.len()),
            ("bass", c.bass.len()),
            ("chords", c.chords.len()),
            ("arp", c.arp.len()),
            ("motion", c.motion.len()),
            ("hall", c.hall.len()),
            ("pad", c.pad.len()),
        ] {
            nonempty(&format!("sound.classic.{n}"), l);
        }
    }
    if let crate::compose::sound::KickTune::Pick(x) = s.kick_tune {
        nonempty("sound.kick_tune.pick", x.len());
    }
    if let Some((x, _)) = s.swing {
        nonempty("sound.swing", x.len());
    }
    // 表の添え字
    for &((a, va), (b, vb)) in s.drum_clash {
        if a >= 5 || b >= 5 || va >= crate::synth::DRUM_VARS || vb >= crate::synth::DRUM_VARS {
            e.push(format!(
                "sound.drum_clash の部品は 0〜4、変種は 0〜{}",
                crate::synth::DRUM_VARS - 1
            ));
        }
    }
    if s.lead_harm
        .is_some_and(|x| x.iter().any(|v| !(-7..=-1).contains(v)))
    {
        e.push("sound.lead_harm は -7〜-1 にしてください".into());
    }
    // パターンの名前 (リズムの表): 組み込みの譜面の部品 (`PATTERNS`) か、組み込みのジャンルが同じ項目で使う名前
    let known = known_names();
    let dense = [r.dense.0, r.dense.1, r.setup_bass];
    let drums = r.drums.iter().flatten().flat_map(|x| x.iter());
    let names = r
        .bass
        .iter()
        .chain(r.sparse)
        .chain(&dense)
        .chain(r.chords)
        .chain(r.arp)
        .chain(r.perc);
    let names = names
        .chain(r.intro_bass.iter().map(|x| &x.0))
        .chain(r.accents.iter().map(|x| &x.0));
    for n in names.chain(drums) {
        if !n.is_empty() && !known.contains(n) {
            e.push(format!("リズムの部品 '{n}' がありません"));
        }
    }
    // 系統ごとの必須 (無いと作曲の途中で取り出せない)。4f は dance だけ (euro・chip は組み込みのフックが前提)
    // (組み込みのジャンルはフックで作るので見ない)
    if d.genre.is_some() {
        // 何もしない
    } else if d.family != Family::Dance {
        e.push(
            "family は dance にしてください (euro・chip はデータのジャンルでは使えません)".into(),
        );
    }
    if d.genre.is_none() && d.form.dance.is_none() {
        e.push("form.dance がありません (dance の形式の確率)".into());
    }
    if d.genre.is_none() && d.rhythm.drums.is_none() {
        e.push("rhythm.drums がありません (dance の刻み)".into());
    }
    if d.genre.is_none() && d.sound.classic.is_none() {
        e.push("sound.classic がありません (上物の音色の型)".into());
    }
    e.sort();
    e.dedup();
    if e.is_empty() {
        Ok(())
    } else {
        Err(e.join("、"))
    }
}

/// リズムの部品として通す名前
fn known_names() -> std::collections::HashSet<&'static str> {
    let mut k: std::collections::HashSet<&str> =
        crate::compose::PATTERNS.iter().map(|x| x.0).collect();
    k.extend(crate::compose::backing::CHORDS.iter().map(|x| x.0));
    k.extend(crate::compose::backing::ARPS.iter().map(|x| x.0));
    for g in crate::GENRES.iter().filter_map(|g| builtin(g.name())) {
        let r = &g.rhythm;
        k.extend(
            r.bass
                .iter()
                .chain(r.sparse)
                .chain(r.chords)
                .chain(r.arp)
                .chain(r.perc),
        );
        k.extend([r.dense.0, r.dense.1, r.setup_bass]);
        k.extend(r.intro_bass.iter().map(|x| x.0));
        k.extend(r.accents.iter().map(|x| x.0));
        k.extend(r.drums.iter().flatten().flat_map(|x| x.iter()));
    }
    k
}

/// 試し作曲: seed 1・2 で 2 回ずつ作り、パニックしないことと同じ譜面になることを見る (描画はしない)。
/// 締切 (時間) は見ない: 別スレッドが要るので、表の長さ (64) と形式の曲の長さ (作曲が 2〜5 分に収める) で暴走を防ぐ
pub(crate) fn trial(d: &'static GenreDef) -> Result<(), String> {
    for seed in [1, 2] {
        let run =
            || std::panic::catch_unwind(|| crate::compose::generate(d, seed, &Options::default()));
        // 起動時はパニックの表示を止める (エラーの行にまとめて出す)。テストは並列に走る他のテストの表示を消さないよう止めない
        #[cfg(not(test))]
        let prev = std::panic::take_hook();
        #[cfg(not(test))]
        std::panic::set_hook(Box::new(|_| {}));
        let (a, b) = (run(), run());
        #[cfg(not(test))]
        std::panic::set_hook(prev);
        match (a, b) {
            (Ok(a), Ok(b)) if a == b => {}
            (Ok(_), Ok(_)) => return Err(format!("seed {seed} で 2 回作った譜面が違います")),
            (Err(p), _) | (_, Err(p)) => {
                let msg = p
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| p.downcast_ref::<&str>().copied())
                    .unwrap_or("");
                return Err(format!("試し作曲 (seed {seed}) で止まりました: {msg}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const EXAMPLE: &str =
        include_str!("../../../../../examples/plugins/example/progressive/genres.yaml");
    const PREFIX: &str = "example/progressive/";

    /// 見本の progressive house を読む (エラー無し、試し作曲も通る)
    pub(crate) fn example() -> &'static GenreDef {
        let mut e = vec![];
        let v = parse(EXAMPLE, "genres.yaml", PREFIX, &mut e);
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(v.len(), 1);
        v[0].0
    }

    #[test]
    fn data_genre_example() {
        let d = example();
        assert_eq!(d.id.as_str(), "example/progressive/progressive_house");
        assert!(d.genre.is_none() && d.seed_salt >= 1 << 63);
        assert_eq!(d.group, super::super::Group::House);
        // 系統は省略でき、既定は「その他」
        let mut e = vec![];
        let v = parse(
            &EXAMPLE.replace("    group: house", "    #"),
            "genres.yaml",
            PREFIX,
            &mut e,
        );
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(v[0].0.group, super::super::Group::Other);
        trial(d).unwrap();
    }

    /// 部品を借りる組み込みのジャンルは、ハイフン入りに揃える前の名前 (別名) でも引ける
    #[test]
    fn data_genre_borrows_by_alias() {
        for name in ["deephouse", "deep-house"] {
            let mut e = vec![];
            let y = EXAMPLE.replace("progs: uplifting", &format!("progs: {name}"));
            parse(&y, "genres.yaml", PREFIX, &mut e);
            assert!(e.is_empty(), "{name}: {e:?}");
        }
        assert_eq!(builtin("jcore").unwrap().id.as_str(), "j-core");
    }

    /// 組み込みのジャンルは検査を通る。外れた値はパニックせずエラーになる
    #[test]
    fn data_genre_rules() {
        for g in crate::GENRES {
            check(g.def()).unwrap_or_else(|e| panic!("{g:?}: {e}"));
        }
        let bad = |from: &str, to: &str, want: &str| {
            assert!(EXAMPLE.contains(from), "{from}");
            let mut e = vec![];
            let v = parse(&EXAMPLE.replacen(from, to, 1), "t.yaml", PREFIX, &mut e);
            assert!(v.is_empty(), "{to}");
            assert!(e.len() == 1 && e[0].contains(want), "{to}: {e:?}");
        };
        // 範囲外
        bad("bpm: [125, 129]", "bpm: [125, 300]", "bpm");
        bad("pad2: 0.6", "pad2: 1.5", "pad2");
        // 重みが 0
        bad(
            "scales: [[minor, 0.6], [dorian, 0.25], [major, 0.15]]",
            "scales: [[minor, 0.0]]",
            "scales",
        );
        // 存在しない名前
        bad("theme: uplifting", "theme: nosuch", "nosuch");
        bad("progs: uplifting", "progs: nosuch", "nosuch");
        bad("lead_layers: uplifting", "lead_layers: nosuch", "nosuch");
        bad("setup_bass: bass_off", "setup_bass: nosuch", "nosuch");
        bad("preset: trance_pluck", "preset: me/x/nosuch", "nosuch");
        bad(
            "lead: [supersaw, trance]",
            "lead: [supersaw, nosuch]",
            "nosuch",
        );
        // 巨大な表
        let many = format!("perc: [{}]", vec!["perc_house"; 65].join(", "));
        bad("perc: [perc_house]", &many, "上限");
        // dance なのに必須が無い
        bad("      dance:\n", "      no_dance:\n", "no_dance");
        bad("    form:\n", "    form:\n      dance: null\n", "duplicate");
        bad("        - [perc_house, perc_house2]\n", "", "5 個");
        bad(
            "      classic:\n",
            "      classic: null\n      unused:\n",
            "unused",
        );
        // NaN・別の作者の名前・数の上限
        bad("feel_energy: -0.2", "feel_energy: .nan", "NaN");
        bad(
            "  example/progressive/progressive_house:",
            "  other/x/y:",
            "名前",
        );
        // 系統
        bad("family: dance", "family: chip", "family");
    }

    /// dance なのに `form.dance`・`rhythm.drums`・`sound.classic` が無いものは、作曲で取り出す前にエラー
    #[test]
    fn data_genre_requires_dance_parts() {
        let mut d = example().clone();
        d.form.dance = None;
        d.rhythm.drums = None;
        d.sound.classic = None;
        let e = check(&d).unwrap_err();
        for w in ["form.dance", "rhythm.drums", "sound.classic"] {
            assert!(e.contains(w), "{e}");
        }
    }
}
