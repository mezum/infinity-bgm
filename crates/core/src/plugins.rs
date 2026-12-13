//! 保存先の `plugins/` から読むデータのプリセット・キット (docs/plugins.md 4.1.9) と、WASM のエフェクト・音源 (4.1.26)。
//!
//! 構成は `plugins/{作者名}/{プラグイン名}/*.yaml`・`*.wasm`。ファイルを読むのは本体だけで、各プラグインのフォルダの中だけを読む
//! (シンボリックリンク・不正な名前のフォルダは辿らない)。中の名前は `作者名/プラグイン名/名前` で、フォルダと食い違う
//! ファイルは読まない。
//! 起動時に 1 回 `load` し、譜面の `preset:`・`kit:` の名前から引く。組み込みは今までどおりコードの
//! まま (`Preset`・`DrumKit` の列挙子) で、データのものは `Preset::Data`・`DrumKit::Data` として同じ型・同じ道を通る。
//! ファイルは信頼できない入力として扱い、大きさ・件数・入れ子の深さに上限を置き、非有限の値・範囲外の値・試し鳴らしで
//! 暴れる音色は読まない (そのファイルの他の項目と、他のファイルは読む)。

use crate::render::{CTRL, Ctx};
use crate::score::Instrument;
use crate::synth::{
    ClapPatch, CymbalPatch, Drum, DrumKind, DrumKit, DrumParams, Field, KickPatch, KitDef,
    SnarePatch, SynthParams, TomPatch, new_instrument,
};
use ibgm_sdk::Instrument as _;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

/// 1 ファイルの大きさの上限 (バイト)
const MAX_FILE_BYTES: u64 = 256 * 1024;
/// WASM の 1 ファイルの大きさの上限 (バイト)
const MAX_WASM_BYTES: u64 = 16 << 20;
/// 読むファイル数の上限
const MAX_FILES: usize = 64;
/// 1 ファイルのプリセット・キットの数の上限 (それぞれ)
const MAX_ENTRIES: usize = 128;
/// YAML の入れ子の深さの上限
const MAX_DEPTH: usize = 16;

#[derive(Default)]
struct Store {
    presets: Vec<(&'static str, SynthParams)>,
    kits: Vec<(&'static str, KitDef)>,
    /// `genres:` のあるファイル (接頭辞, ファイル名, 中身)。ジャンルは作曲 (ibgm-compose) が読む
    genre_files: Vec<(String, String, String)>,
    /// WASM の種類 (登録簿 `fx::registry` が最後に足す)
    wasm: Vec<crate::wasm::Kind>,
    errors: Vec<String>,
}

static STORE: OnceLock<Store> = OnceLock::new();

/// `dir` (保存先の `plugins/`) の `*.yaml` を読んで登録する。読めなかったファイル・項目ごとのエラー
/// (`ファイル:行: 内容`) を返す (起動は続ける)。2 回目以降の呼び出しは何もしない (最初の結果を返す)
pub fn load(dir: &Path) -> &'static [String] {
    &STORE.get_or_init(|| read_dir(dir)).errors
}

/// 起動時に読めなかったファイル・項目のエラー (未読込なら空)
pub fn errors() -> &'static [String] {
    STORE.get().map_or(&[], |s| &s.errors)
}

/// `genres:` のあるファイル (接頭辞 `作者名/プラグイン名/`, ファイル名, 中身)。読み込みの規則 (場所・大きさ・名前) は
/// プリセット・キットと同じで、中身の検査は作曲の側 (`ibgm_compose::load_genres`) がする
pub fn genre_files() -> &'static [(String, String, String)] {
    STORE.get().map_or(&[], |s| &s.genre_files)
}

/// 読み込んだ WASM の種類 (未読込なら空)
pub(crate) fn wasm_kinds() -> &'static [crate::wasm::Kind] {
    STORE.get().map_or(&[], |s| &s.wasm)
}

/// データのプリセット (名前は登録簿の &'static str)
pub(crate) fn preset(name: &str) -> Option<(&'static str, &'static SynthParams)> {
    let s = STORE.get()?;
    s.presets.iter().find(|p| p.0 == name).map(|p| (p.0, &p.1))
}

/// データのキット
pub(crate) fn kit(name: &str) -> Option<(&'static str, &'static KitDef)> {
    let s = STORE.get()?;
    s.kits.iter().find(|p| p.0 == name).map(|p| (p.0, &p.1))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFile {
    format: u32,
    #[serde(default)]
    presets: BTreeMap<String, serde_saphyr::Spanned<SynthParams>>,
    #[serde(default)]
    kits: BTreeMap<String, serde_saphyr::Spanned<KitEntry>>,
    /// データのジャンル (中身は作曲の側が読む)
    #[serde(default)]
    genres: BTreeMap<String, serde::de::IgnoredAny>,
}

/// キット: 組み込みのキット (base) の値を種類ごとに部分上書きする
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KitEntry {
    #[serde(default)]
    base: DrumKit,
    kick: Option<KickPatch>,
    tom: Option<TomPatch>,
    snare: Option<SnarePatch>,
    clap: Option<ClapPatch>,
    cymbal: Option<CymbalPatch>,
}

/// 読んだ 1 ファイルの中身 (名前は未登録) と、ジャンルがあるか
type Parsed = (Vec<(String, SynthParams)>, Vec<(String, KitDef)>, bool);

/// 作者名・プラグイン名・項目名に使える文字 (英小文字・数字・`_`・`-`、64 文字まで)。`.` や区切り文字を含まないので
/// `..`・絶対パス・ドライブ名にはならない。大文字は大小を区別しない OS (macOS・Windows) で別名にならないよう不可
pub(crate) fn valid_part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// `dir` の中の項目 (シンボリックリンクは辿らずエラーに。種類は symlink_metadata で見る。Windows のジャンクションも
/// is_symlink になる)
fn entries(
    dir: &Path,
    errors: &mut Vec<String>,
) -> Vec<(String, std::path::PathBuf, std::fs::FileType)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut v = vec![];
    for e in rd.flatten() {
        let path = e.path();
        let Ok(ft) = std::fs::symlink_metadata(&path).map(|m| m.file_type()) else {
            continue;
        };
        if ft.is_symlink() {
            errors.push(format!(
                "{}: シンボリックリンクは辿りません",
                path.display()
            ));
            continue;
        }
        v.push((e.file_name().to_string_lossy().into_owned(), path, ft));
    }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// `plugins/{作者名}/{プラグイン名}/*.yaml`・`*.wasm` を (接頭辞 `作者名/プラグイン名/`, パス) で列挙する
fn plugin_files(dir: &Path, errors: &mut Vec<String>) -> Vec<(String, std::path::PathBuf)> {
    let mut files = vec![];
    for (author, apath, ft) in entries(dir, errors) {
        if !ft.is_dir() {
            continue;
        }
        if !valid_part(&author) {
            errors.push(format!(
                "{}: 作者名のフォルダは英小文字・数字・_・- にしてください (読みません)",
                apath.display()
            ));
            continue;
        }
        for (plugin, ppath, ft) in entries(&apath, errors) {
            if !ft.is_dir() {
                continue;
            }
            if !valid_part(&plugin) {
                errors.push(format!(
                    "{}: プラグイン名のフォルダは英小文字・数字・_・- にしてください (読みません)",
                    ppath.display()
                ));
                continue;
            }
            for (name, f, ft) in entries(&ppath, errors) {
                if ft.is_file() && (name.ends_with(".yaml") || name.ends_with(".wasm")) {
                    files.push((format!("{author}/{plugin}/"), f));
                }
            }
        }
    }
    files
}

fn read_dir(dir: &Path) -> Store {
    let mut st = Store::default();
    // 無い・読めない (権限など) は「プラグイン無し」 (今と同じ動作)。フォルダが無いのは普通なのでエラーにしない
    let mut files = plugin_files(dir, &mut st.errors);
    if files.len() > MAX_FILES {
        st.errors.push(format!(
            "{}: yaml・wasm が {} 個あります。名前順の先頭 {MAX_FILES} 個だけ読みます",
            dir.display(),
            files.len()
        ));
        files.truncate(MAX_FILES);
    }
    // (名前, 値, 出どころ)。同じ名前が 2 か所にあればどちらも使わない (後勝ち・先勝ちにしない)
    let (mut presets, mut kits, mut wasm) = (vec![], vec![], vec![]);
    for (prefix, f) in &files {
        let name = f.display().to_string();
        if name.ends_with(".wasm") {
            let r = match std::fs::metadata(f) {
                Ok(m) if m.len() > MAX_WASM_BYTES => Err(format!(
                    "大きすぎます ({} バイト。上限 {MAX_WASM_BYTES})",
                    m.len()
                )),
                _ => std::fs::read(f)
                    .map_err(|e| e.to_string())
                    .and_then(|b| crate::wasm::load(&b, Some(prefix))),
            };
            match r {
                Ok(ks) => wasm.extend(
                    ks.into_iter()
                        .map(|k| (k.name().to_string(), k, name.clone())),
                ),
                Err(e) => st.errors.push(format!("{name}: {e}")),
            }
            continue;
        }
        let text = match std::fs::metadata(f) {
            Ok(m) if m.len() > MAX_FILE_BYTES => {
                st.errors.push(format!(
                    "{name}: 大きすぎます ({} バイト。上限 {MAX_FILE_BYTES})",
                    m.len()
                ));
                continue;
            }
            _ => match std::fs::read_to_string(f) {
                Ok(t) => t,
                Err(e) => {
                    st.errors.push(format!("{name}: {e}"));
                    continue;
                }
            },
        };
        let (p, k, g) = parse(&text, &name, prefix, &mut st.errors);
        if g {
            st.genre_files.push((prefix.clone(), name.clone(), text));
        }
        presets.extend(p.into_iter().map(|(n, v)| (n, v, name.clone())));
        kits.extend(k.into_iter().map(|(n, v)| (n, v, name.clone())));
    }
    st.presets = dedup(presets, "プリセット", &mut st.errors);
    st.kits = dedup(kits, "キット", &mut st.errors);
    // エフェクトと音源は登録簿の名前空間が別なので、重なりも別に見る
    let (fx, inst): (Vec<_>, Vec<_>) = wasm
        .into_iter()
        .partition(|k| matches!(k.1, crate::wasm::Kind::Fx(_)));
    st.wasm = dedup(fx, "エフェクト", &mut st.errors)
        .into_iter()
        .chain(dedup(inst, "音源", &mut st.errors))
        .map(|k| k.1)
        .collect();
    st
}

/// 名前が重なったものを全部外して、名前を &'static str にする (起動時に 1 回だけなので leak でよい)
fn dedup<T>(
    v: Vec<(String, T, String)>,
    what: &str,
    errors: &mut Vec<String>,
) -> Vec<(&'static str, T)> {
    let mut out = vec![];
    let dup = |n: &str| v.iter().filter(|x| x.0 == n).count() > 1;
    let mut reported = std::collections::HashSet::new();
    let dups: Vec<bool> = v.iter().map(|x| dup(&x.0)).collect();
    for ((n, t, file), d) in v.into_iter().zip(dups) {
        if d {
            if reported.insert(n.clone()) {
                errors.push(format!(
                    "{what} '{n}' が複数のファイルにあります (どれも使いません): {file} ほか"
                ));
            }
            continue;
        }
        out.push((&*Box::leak(n.into_boxed_str()), t));
    }
    out
}

/// 1 ファイルを読む。項目ごとの検査で外れたものはエラーに足して読み飛ばす
fn parse(text: &str, file: &str, prefix: &str, errors: &mut Vec<String>) -> Parsed {
    let mut opts = serde_saphyr::Options::default();
    if let Some(b) = opts.budget.as_mut() {
        b.max_depth = MAX_DEPTH;
    }
    let df: DataFile = match serde_saphyr::from_str_with_options(text, opts) {
        Ok(d) => d,
        Err(e) => {
            let line = e
                .location()
                .map_or(String::new(), |l| format!("{}:", l.line()));
            // 1 行目だけ (下にソースの抜き書きが続く)
            let msg = e.to_string();
            errors.push(format!(
                "{file}:{line} {}",
                msg.lines().next().unwrap_or("")
            ));
            return Default::default();
        }
    };
    if df.format != 1 {
        errors.push(format!(
            "{file}: format {} は読めません (format: 1 のみ)",
            df.format
        ));
        return Default::default();
    }
    if df.presets.len() > MAX_ENTRIES || df.kits.len() > MAX_ENTRIES {
        errors.push(format!(
            "{file}: プリセット・キットはそれぞれ {MAX_ENTRIES} 個までです"
        ));
        return Default::default();
    }
    // フォルダと違う作者・プラグインを名乗る項目があれば、そのファイルは丸ごと読まない
    if let Some(n) = df
        .presets
        .keys()
        .chain(df.kits.keys())
        .chain(df.genres.keys())
        .find(|n| !check_name(n, prefix))
    {
        errors.push(format!(
            "{file}: '{n}' は名前が `{prefix}名前` (名前は英小文字・数字・_・-) ではありません。このファイルは読みません"
        ));
        return Default::default();
    }
    let mut out = Parsed::default();
    out.2 = !df.genres.is_empty();
    for (name, v) in df.presets {
        let at = format!("{file}:{}", v.defined.line());
        let mut p = v.value;
        // 差分の基準は読み込んだ値そのもの (preset フィールドは譜面側で名前に置き換わる)
        p.preset = None;
        match check_preset(&p) {
            Ok(()) => out.0.push((name, p)),
            Err(e) => errors.push(format!("{at}: プリセット '{name}': {e}")),
        }
    }
    for (name, v) in df.kits {
        let at = format!("{file}:{}", v.defined.line());
        let k = v.value;
        let mut d = crate::synth::builtin_kit(k.base);
        let r = (|| {
            if let DrumKit::Data(_) = k.base {
                return Err("base は組み込みのキットにしてください".to_string());
            }
            if let Some(p) = k.kick {
                d.kick.apply(p);
            }
            if let Some(p) = k.tom {
                d.tom.apply(p);
            }
            if let Some(p) = k.snare {
                d.snare.apply(p);
            }
            if let Some(p) = k.clap {
                d.clap.apply(p);
            }
            if let Some(p) = k.cymbal {
                d.cymbal.apply(p);
            }
            check_kit(&d)
        })();
        match r {
            Ok(()) => out.1.push((name, d)),
            Err(e) => errors.push(format!("{at}: キット '{name}': {e}")),
        }
    }
    out
}

/// 項目の名前は `作者名/プラグイン名/名前` (接頭辞はフォルダから決まる。組み込みと重ならないよう `/` を含む)
fn check_name(n: &str, prefix: &str) -> bool {
    n.strip_prefix(prefix).is_some_and(valid_part)
}

/// 試し鳴らしの出力の許容 (エフェクトのプラグインの検査と同じ)
fn sane(l: &[f32], r: &[f32]) -> bool {
    l.iter().chain(r).all(|v| v.is_finite() && v.abs() < 50.0)
}

fn ctx(f: usize) -> Ctx {
    Ctx {
        sr: crate::SAMPLE_RATE as f32,
        spb: crate::SAMPLE_RATE as f32 / 2.0,
        beat: f as f64 / (crate::SAMPLE_RATE as f64 / 2.0),
        frame: f as u64,
    }
}

/// 非有限の値を拒否し、低・中・高の音を鳴らして出力が暴れないことを確かめる
fn check_preset(p: &SynthParams) -> Result<(), String> {
    // 全フィールドを書き出して見る (非有限は基準と必ず違うので差分に出る)
    let y = serde_saphyr::to_string(p).map_err(|e| e.to_string())?;
    if y.contains(".nan") || y.contains(".inf") || y.contains("NaN") || y.contains("inf") {
        return Err("NaN・無限大の値があります".into());
    }
    let sr = crate::SAMPLE_RATE as f32;
    let mut inst = new_instrument(&Instrument::Synth(p.clone()), 1, sr)?;
    let (mut l, mut r) = ([0f32; CTRL], [0f32; CTRL]);
    // 2 秒: 0.5 秒ごとに 36・60・84 を 0.4 秒ずつ
    for b in 0..(2 * crate::SAMPLE_RATE as usize / CTRL) {
        let f = b * CTRL;
        inst.control(&ctx(f));
        if f.is_multiple_of(24000) && f < 72000 {
            let m = 36.0 + 24.0 * (f / 24000) as f32;
            inst.note_on(1 + f as u32, Some(m), 1.0, false, 19200, 0);
        }
        inst.render(&mut l, &mut r);
        if !sane(&l, &r) {
            return Err("試し鳴らしで出力が NaN か大きすぎます (±50 超)".into());
        }
    }
    Ok(())
}

/// キットの値の範囲 (組み込みの値を十分に含む。外れたら拒否) と、全種類の試し鳴らし
fn check_kit(d: &KitDef) -> Result<(), String> {
    let (k, t, s, c, y) = (&d.kick, &d.tom, &d.snare, &d.clap, &d.cymbal);
    let ranges: [(&str, f32, f32, f32); 38] = [
        ("kick.f", k.f, 10.0, 2000.0),
        ("kick.sweep", k.sweep, 0.0, 32.0),
        ("kick.pitch", k.pitch, 0.0005, 2.0),
        ("kick.decay", k.decay, 0.005, 5.0),
        ("kick.click", k.click, 0.0, 4.0),
        ("kick.click_t", k.click_t, 0.0001, 1.0),
        ("kick.drive", k.drive, 0.1, 10.0),
        ("kick.gain", k.gain, 0.0, 4.0),
        ("kick.punch", k.punch, 0.0, 10.0),
        ("kick.punch_t", k.punch_t, 0.0, 1.0),
        ("tom.f", t.f, 10.0, 4000.0),
        ("tom.drop", t.drop, 0.0, 8.0),
        ("tom.pitch", t.pitch, 0.0005, 2.0),
        ("tom.decay", t.decay, 0.005, 5.0),
        ("tom.noise", t.noise, 0.0, 4.0),
        ("snare.f", s.f, 10.0, 4000.0),
        ("snare.sweep", s.sweep, 0.0, 4000.0),
        ("snare.pitch", s.pitch, 0.0005, 2.0),
        ("snare.decay", s.decay, 0.005, 5.0),
        ("snare.body", s.body, 0.0, 4.0),
        ("snare.noise", s.noise, 0.0, 4.0),
        ("snare.noise_t", s.noise_t, 0.005, 5.0),
        ("snare.hp", s.hp, 20.0, 16000.0),
        ("snare.gate", s.gate, 0.0, 5.0),
        ("clap.bp", c.bp, 20.0, 16000.0),
        ("clap.q", c.q, 0.05, 4.0),
        ("clap.win", c.win, 0.0, 0.2),
        ("clap.gap", c.gap, 0.001, 0.1),
        ("clap.tail", c.tail, 0.005, 5.0),
        ("clap.level", c.level, 0.0, 4.0),
        ("clap.gain", c.gain, 0.0, 4.0),
        ("cymbal.filter", y.filter, 0.1, 2.0),
        ("cymbal.mix", y.mix, 0.0, 1.0),
        ("cymbal.ride_mix", y.ride_mix, 0.0, 1.0),
        ("cymbal.metal", y.metal, 0.25, 2.0),
        ("cymbal.decay", y.decay, 0.05, 10.0),
        ("cymbal.gain", y.gain, 0.0, 4.0),
        ("cymbal.ride_gain", y.ride_gain, 0.0, 4.0),
    ];
    for (n, v, lo, hi) in ranges {
        // NaN は contains が false になるのでここで落ちる
        if !(lo..=hi).contains(&v) {
            return Err(format!("{n}: {v} は範囲外です ({lo}〜{hi})"));
        }
    }
    let sr = crate::SAMPLE_RATE as f32;
    use DrumKind as D;
    let kinds = [
        D::Kick,
        D::Snare,
        D::Clap,
        D::Hat,
        D::OpenHat,
        D::Tom,
        D::Crash,
        D::Ride,
        D::Riser,
        D::Fall,
        D::Rim,
        D::Cowbell,
        D::Impact,
        D::SubDrop,
        D::Uplifter,
        D::Downlifter,
        D::WindChime,
    ];
    for kind in kinds {
        let p = DrumParams {
            kind,
            kit: d.base,
            ..Default::default()
        };
        let mut inst = Drum::with_def(&p, d.clone(), 1, sr);
        let (mut l, mut r) = ([0f32; CTRL], [0f32; CTRL]);
        for b in 0..(crate::SAMPLE_RATE as usize / CTRL) {
            let f = b * CTRL;
            inst.control(&ctx(f));
            if f == 0 {
                inst.note_on(1, None, 1.0, false, 24000, 0);
            }
            inst.render(&mut l, &mut r);
            if !sane(&l, &r) {
                return Err(format!(
                    "{kind:?} の試し鳴らしで出力が NaN か大きすぎます (±50 超)"
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> (Parsed, Vec<String>) {
        let mut e = vec![];
        let p = parse(text, "t.yaml", "me/pk/", &mut e);
        (p, e)
    }

    /// 新規の一時ディレクトリ (テストごとに別名)
    fn tmp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ibgm-plugins-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn plugin_data_reads_preset_and_kit() {
        let ((p, k, _), e) = run(
            "format: 1\npresets:\n  me/pk/pad:\n    preset: pad\n    release: 2.0\nkits:\n  me/pk/kit:\n    base: house\n    kick: {f: 50}\n",
        );
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(p[0].0, "me/pk/pad");
        assert_eq!(p[0].1.release, 2.0);
        assert_eq!(p[0].1.preset, None);
        let pad = crate::synth::Preset::base(Some(crate::synth::Preset::Pad));
        assert_eq!(p[0].1.unison, pad.unison);
        assert_eq!(k[0].1.kick.f, 50.0);
        let house = crate::synth::builtin_kit(DrumKit::House);
        assert_eq!(k[0].1.kick.sweep, house.kick.sweep);
        // リポジトリの見本 (examples/plugins/) が読める
        let mut e = vec![];
        let text = include_str!("../../../examples/plugins/example/basic/sounds.yaml");
        let (p, k, _) = parse(text, "sounds.yaml", "example/basic/", &mut e);
        assert!(e.is_empty() && p.len() == 1 && k.len() == 1, "{e:?}");
        // 組み込みのキットは全部、範囲と試し鳴らしの検査を通る (範囲が組み込みの値を含む)
        for (kit, _) in DrumKit::BUILTIN {
            check_kit(&crate::synth::builtin_kit(kit)).unwrap();
        }
    }

    #[test]
    fn plugin_data_rejects_name_outside_folder() {
        // フォルダ (me/pk) と違う作者・プラグインを名乗るファイルは丸ごと読まない
        for bad in [
            "other/pk/x",
            "me/other/x",
            "pad2",
            "me/pk/X",
            "me/pk/",
            "me/pk/a/b",
            "me/pk/../x",
        ] {
            let ((p, _, _), e) = run(&format!(
                "format: 1\npresets:\n  me/pk/ok: {{}}\n  '{bad}': {{}}\n"
            ));
            assert!(p.is_empty() && e.len() == 1, "{bad}: {e:?}");
        }
    }

    #[test]
    fn plugin_data_rejects_unknown_field() {
        let (_, e) = run("format: 1\npresets:\n  me/pk/a: {relase: 1}\n");
        assert!(e[0].contains("t.yaml:3:"), "{e:?}");
        let (_, e) = run("format: 1\nextra: 1\n");
        assert_eq!(e.len(), 1, "{e:?}");
    }

    #[test]
    fn plugin_data_rejects_nan_and_inf() {
        let (p, e) = run(
            "format: 1\npresets:\n  me/pk/a: {detune: .nan}\n  me/pk/b: {release: .inf}\nkits:\n  me/pk/k: {kick: {decay: .nan}}\n",
        );
        assert!(p.0.is_empty() && p.1.is_empty());
        assert_eq!(e.len(), 3, "{e:?}");
    }

    #[test]
    fn plugin_data_rejects_out_of_range() {
        // キットは値の範囲で、プリセットは試し鳴らしで
        let (p, e) =
            run("format: 1\nkits:\n  me/pk/k: {kick: {decay: -1}}\n  me/pk/ok: {tom: {f: 200}}\n");
        assert_eq!(p.1.len(), 1, "{e:?}");
        assert!(e[0].contains("kick.decay"), "{e:?}");
        let (p, e) = run("format: 1\npresets:\n  me/pk/a: {osc2: saw, osc2_level: 1000000}\n");
        assert!(p.0.is_empty() && e.len() == 1, "{e:?}");
    }

    #[test]
    fn plugin_data_rejects_deep_nesting() {
        let deep = format!(
            "format: 1\npresets:\n  me/pk/a: {}{}\n",
            "[".repeat(5000),
            "]".repeat(5000)
        );
        let (p, e) = run(&deep);
        assert!(p.0.is_empty() && e.len() == 1, "{e:?}");
    }

    #[test]
    fn plugin_data_rejects_huge_and_many_and_duplicate() {
        let dir = tmp("limits");
        let (a, b) = (dir.join("me/a"), dir.join("me/b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("big.yaml"), " ".repeat(MAX_FILE_BYTES as usize + 1)).unwrap();
        std::fs::write(
            a.join("x.yaml"),
            "format: 1\npresets:\n  me/a/x: {}\n  me/a/y: {}\n",
        )
        .unwrap();
        std::fs::write(a.join("x2.yaml"), "format: 1\npresets:\n  me/a/x: {}\n").unwrap();
        let many: String = (0..=MAX_ENTRIES)
            .map(|i| format!("  me/b/p{i}: {{}}\n"))
            .collect();
        std::fs::write(b.join("c.yaml"), format!("format: 1\npresets:\n{many}")).unwrap();
        std::fs::write(b.join("d.yaml"), "format: 2\n").unwrap();
        let st = read_dir(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        // me/a/x は 2 か所にあるので使わない。me/a/y だけ
        assert_eq!(
            st.presets.iter().map(|p| p.0).collect::<Vec<_>>(),
            ["me/a/y"]
        );
        assert_eq!(st.errors.len(), 4, "{:?}", st.errors);
        assert!(
            st.errors
                .iter()
                .any(|e| e.contains("big.yaml") && e.contains("大きすぎ"))
        );
        assert!(st.errors.iter().any(|e| e.contains("me/a/x")));
    }

    #[test]
    fn plugin_data_path_rules() {
        let dir = tmp("paths");
        let ok = "format: 1\npresets:\n  me/pk/p: {}\n";
        // 正しい置き場所
        std::fs::create_dir_all(dir.join("me/pk")).unwrap();
        std::fs::write(dir.join("me/pk/a.yaml"), ok).unwrap();
        // 不正な名前のフォルダ (大文字・`.` 始まり・空白) は読まない
        for bad in ["Ab/pk", ".me/pk", "me/.pk", "m e/pk"] {
            std::fs::create_dir_all(dir.join(bad)).unwrap();
            std::fs::write(dir.join(bad).join("a.yaml"), ok).unwrap();
        }
        // plugins/ 直下・作者のフォルダ直下の yaml は読まない
        std::fs::write(dir.join("top.yaml"), ok).unwrap();
        std::fs::write(dir.join("me/top.yaml"), ok).unwrap();
        // フォルダの外を指すリンク (フォルダ・ファイル) は辿らない
        #[cfg(unix)]
        {
            let out = tmp("outside");
            std::fs::create_dir_all(out.join("pk")).unwrap();
            std::fs::write(
                out.join("pk/a.yaml"),
                "format: 1\npresets:\n  ev/pk/p: {}\n",
            )
            .unwrap();
            std::os::unix::fs::symlink(&out, dir.join("ev")).unwrap();
            std::fs::create_dir_all(dir.join("me/lk")).unwrap();
            std::os::unix::fs::symlink(out.join("pk/a.yaml"), dir.join("me/lk/a.yaml")).unwrap();
            let st = read_dir(&dir);
            std::fs::remove_dir_all(&out).unwrap();
            assert_eq!(
                st.errors
                    .iter()
                    .filter(|e| e.contains("シンボリックリンク"))
                    .count(),
                2
            );
        }
        let st = read_dir(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            st.presets.iter().map(|p| p.0).collect::<Vec<_>>(),
            ["me/pk/p"]
        );
        // 不正な名前のフォルダはそれぞれエラーに出る (読まない)
        assert!(
            st.errors
                .iter()
                .filter(|e| e.contains("フォルダは"))
                .count()
                >= 3,
            "{:?}",
            st.errors
        );
    }

    /// 譜面から名前で引け、保存 (差分の書き出し) して読み直しても同じ。このテストバイナリで登録簿を埋めるのはここだけ
    #[test]
    fn plugin_data_score_roundtrip() {
        let dir = tmp("roundtrip");
        std::fs::create_dir_all(dir.join("me/pk")).unwrap();
        std::fs::write(
            dir.join("me/pk/a.yaml"),
            "format: 1\npresets:\n  me/pk/p: {preset: pad, release: 2.5}\nkits:\n  me/pk/k: {base: house, kick: {f: 50}}\n",
        )
        .unwrap();
        let errs = load(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(errs.is_empty(), "{errs:?}");
        for src in [
            "{type: synth, preset: me/pk/p, attack: 0.3}",
            "{type: drum, kind: kick, kit: me/pk/k, var: 1}",
        ] {
            let a: Instrument = serde_saphyr::from_str(src).unwrap();
            let y = serde_saphyr::to_string(&a).unwrap();
            assert!(y.contains("me/pk/"), "{y}");
            let b: Instrument = serde_saphyr::from_str(&y).unwrap();
            assert_eq!(serde_saphyr::to_string(&b).unwrap(), y);
            if let Instrument::Synth(s) = &b {
                // 差分の基準はデータのプリセット (release は書き出さずに 2.5 のまま)
                assert_eq!((s.release, s.attack), (2.5, 0.3));
            }
        }
        // 無い名前はエラー (パニックしない)
        let r: Result<Instrument, _> = serde_saphyr::from_str("{type: synth, preset: me/pk/none}");
        assert!(r.unwrap_err().to_string().contains("me/pk/none"));
    }

    /// `plugins/{作者}/{プラグイン}/*.wasm` を読む。同じ名前が 2 つあればどちらも使わない、名前がフォルダと合わなければ読まない、大きすぎれば読まない
    #[test]
    fn plugin_wasm_load_rules() {
        let gain = include_bytes!("../../../examples/plugins/example/basic/gain.wasm");
        let dir = tmp("wasm");
        std::fs::create_dir_all(dir.join("example/basic")).unwrap();
        std::fs::create_dir_all(dir.join("example/dup")).unwrap();
        std::fs::create_dir_all(dir.join("other/pk")).unwrap();
        std::fs::write(dir.join("example/basic/gain.wasm"), gain).unwrap();
        let st = read_dir(&dir);
        let names: Vec<_> = st.wasm.iter().map(|k| k.name()).collect();
        assert_eq!(names, ["example/basic/gain"]);
        assert!(st.errors.is_empty(), "{:?}", st.errors);
        // 同じ名前が 2 ファイル
        std::fs::write(dir.join("example/basic/gain2.wasm"), gain).unwrap();
        // フォルダと違う名前・大きすぎ
        std::fs::write(dir.join("other/pk/gain.wasm"), gain).unwrap();
        let f = std::fs::File::create(dir.join("other/pk/big.wasm")).unwrap();
        f.set_len(MAX_WASM_BYTES + 1).unwrap();
        let st = read_dir(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(st.wasm.is_empty());
        assert_eq!(st.errors.len(), 3, "{:?}", st.errors);
        assert!(st.errors.iter().any(|e| e.contains("複数のファイル")));
        assert!(
            st.errors
                .iter()
                .any(|e| e.contains("big.wasm") && e.contains("大きすぎ"))
        );
    }

    #[test]
    fn plugin_data_missing_dir_is_empty() {
        let st = read_dir(Path::new("/nonexistent/ibgm/plugins"));
        assert!(st.presets.is_empty() && st.kits.is_empty() && st.errors.is_empty());
    }
}
