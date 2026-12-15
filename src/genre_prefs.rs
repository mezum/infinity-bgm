//! ジャンルの選び方の保存 (`<保存先>/genres.state`、中身は手で編集できる YAML)。
//! 前回の選択 (`last`) と名前つきのプリセット (`presets`)。どちらもジャンルの ON/OFF だけ (明るさ・つなぎは持たない)。
//! GUI が選択・プリセットを変えるたびに書き、起動時に読む (`--resume` が無くても)。
//! 画面の作りから独立させてある (状態とファイルだけ。画面は [`crate::ui`])
//!
//! ```yaml
//! last: [deep-house, piano-house]
//! presets:
//! - name: 配信 A
//!   genres: [deep-house, uplifting, psytrance]
//! ```

use crate::score::GenreId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// ファイルの名前 (譜面の保存先に置く。.yaml にしないのは「譜面を開く」と再開の履歴に混ぜないため)
pub const FILE: &str = "genres.state";
/// プリセットの数の上限
pub const MAX_PRESETS: usize = 8;

/// ジャンルごとの ON/OFF (登録簿 [`crate::compose::genres`] の順)。全部 OFF は全ジャンル扱い
pub type GenreToggles = Vec<bool>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GenrePrefs {
    /// 前回の選択 (ON のジャンルの名前。空なら全部)
    pub last: Vec<GenreId>,
    pub presets: Vec<Preset>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    /// ON のジャンルの名前 (空なら全部)
    #[serde(default)]
    pub genres: Vec<GenreId>,
}

pub fn path(save_dir: &Path) -> PathBuf {
    save_dir.join(FILE)
}

/// 読む。無ければ Ok(None)。壊れていればエラー (呼び出し側は警告を出して空のまま動く。
/// 壊れたファイルは書き直す前に `genres.state.broken` に写して残す)
pub fn read(path: &Path) -> Result<Option<GenrePrefs>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut p: GenrePrefs = serde_saphyr::from_str(&text).map_err(|e| {
        let _ = std::fs::copy(path, path.with_extension("state.broken"));
        format!("{}: {e}", path.display())
    })?;
    p.presets.truncate(MAX_PRESETS);
    Ok(Some(p))
}

pub fn write(path: &Path, p: &GenrePrefs) -> Result<(), String> {
    crate::resume::write(path, p)
}

/// 名前の一覧 → ON/OFF。空は全部 ON。登録簿に無い名前 (外したジャンル・書き間違い) は飛ばして 2 つ目に返す
pub fn toggles(ids: &[GenreId]) -> (GenreToggles, Vec<String>) {
    let all = crate::compose::genres();
    if ids.is_empty() {
        return (vec![true; all.len()], vec![]);
    }
    let mut on = vec![false; all.len()];
    let mut unknown = vec![];
    for g in ids {
        // 別名は正規の名前に直す
        match crate::compose::find_genre(g.as_str())
            .and_then(|d| all.iter().position(|x| x.id == d.id))
        {
            Some(i) => on[i] = true,
            None => unknown.push(g.as_str().to_string()),
        }
    }
    (on, unknown)
}

/// ON/OFF → 名前の一覧。全部 ON は空 (= 全ジャンル。後でジャンルが増えてもそれも入る)
pub fn ids(on: &[bool]) -> Vec<GenreId> {
    if on.iter().all(|x| *x) {
        return vec![];
    }
    crate::compose::genres()
        .iter()
        .zip(on)
        .filter(|(_, on)| **on)
        .map(|(d, _)| d.id)
        .collect()
}

/// 同じ選択か (全部 OFF と全部 ON はどちらも全ジャンルなので同じ)
pub fn same(a: &[bool], b: &[bool]) -> bool {
    let all = |v: &[bool]| v.iter().all(|x| *x) || v.iter().all(|x| !x);
    a == b || (all(a) && all(b))
}

impl GenrePrefs {
    /// 名前 `name` のプリセットに `on` を保存する (同じ名前があれば上書き)。名前が空・数が上限ならエラー
    pub fn save_preset(&mut self, name: &str, on: &[bool]) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("プリセットの名前を入れてください".into());
        }
        let genres = ids(on);
        let full = self.presets.len() >= MAX_PRESETS;
        match self.presets.iter_mut().find(|p| p.name == name) {
            Some(p) => p.genres = genres,
            None if full => {
                return Err(format!(
                    "プリセットは {MAX_PRESETS} 個まで (どれかを削除してください)"
                ));
            }
            None => self.presets.push(Preset {
                name: name.into(),
                genres,
            }),
        }
        Ok(())
    }

    /// 名前 `name` のプリセットを消す。無ければ false
    pub fn delete_preset(&mut self, name: &str) -> bool {
        let n = self.presets.len();
        self.presets.retain(|p| p.name != name.trim());
        self.presets.len() != n
    }

    /// いまの選択 `on` と同じ中身のプリセットの名前 (先のもの)
    pub fn matching(&self, on: &[bool]) -> Option<&str> {
        self.presets
            .iter()
            .find(|p| same(on, &toggles(&p.genres).0))
            .map(|p| p.name.as_str())
    }
}

/// 起動時のジャンルの選択。優先順位: `--resume` で読めた前回の状態 > `--genre` の引数 > このファイルの `last` > 全部。
/// `resume` は再開の状態ファイルのジャンル (読めたときだけ Some)。知らない名前は警告を標準エラーに出して飛ばす
pub fn startup(
    resume: Option<&[GenreId]>,
    arg: &[GenreId],
    prefs: Option<&GenrePrefs>,
) -> GenreToggles {
    let ids = match (resume, prefs) {
        (Some(r), _) => r,
        _ if !arg.is_empty() => arg,
        (None, Some(p)) => &p.last,
        (None, None) => &[],
    };
    let (on, unknown) = toggles(ids);
    if !unknown.is_empty() {
        eprintln!("知らないジャンルを飛ばしました: {}", unknown.join(", "));
    }
    on
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::{GENRES, Genre};

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "infinity-bgm-genre-prefs-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn only(g: Genre) -> GenreToggles {
        GENRES.map(|x| x == g).to_vec()
    }

    #[test]
    fn write_then_read_and_presets() {
        let d = tmp_dir("rw");
        let p = path(&d);
        assert_eq!(read(&p), Ok(None), "無ければ None");
        let mut prefs = GenrePrefs {
            last: ids(&only(Genre::DeepHouse)),
            ..GenrePrefs::default()
        };
        prefs
            .save_preset(" 配信 A ", &only(Genre::Psytrance))
            .unwrap();
        prefs.save_preset("全部", &[true; GENRES.len()]).unwrap();
        assert_eq!(prefs.presets[0].name, "配信 A");
        assert_eq!(prefs.presets[1].genres, vec![], "全部 ON は空");
        // 同じ名前は上書き
        prefs.save_preset("配信 A", &only(Genre::Eurobeat)).unwrap();
        assert_eq!(prefs.presets.len(), 2);
        assert_eq!(prefs.matching(&only(Genre::Eurobeat)), Some("配信 A"));
        // 全部 OFF と全部 ON は同じ (全ジャンル)
        assert_eq!(prefs.matching(&[false; GENRES.len()]), Some("全部"));
        assert!(prefs.save_preset("  ", &only(Genre::Eurobeat)).is_err());
        write(&p, &prefs).unwrap();
        assert_eq!(read(&p), Ok(Some(prefs.clone())));
        // 上限
        for i in 0..MAX_PRESETS - 2 {
            prefs
                .save_preset(&format!("p{i}"), &only(Genre::Chiptune))
                .unwrap();
        }
        assert!(
            prefs
                .save_preset("もう 1 つ", &only(Genre::Chiptune))
                .is_err()
        );
        assert!(prefs.delete_preset("p0") && !prefs.delete_preset("p0"));
        prefs
            .save_preset("もう 1 つ", &only(Genre::Chiptune))
            .unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 手で編集した形 (流れ形式・別名・知らない名前・名前の無い項目) と壊れたファイル
    #[test]
    fn hand_edited_and_broken_files() {
        let d = tmp_dir("bad");
        std::fs::create_dir_all(&d).unwrap();
        let p = path(&d);
        std::fs::write(
            &p,
            "last: [nosuch, Deep-House]\npresets:\n  - name: x\n    genres: [psytrance, nosuch2]\n",
        )
        .unwrap();
        let prefs = read(&p).unwrap().unwrap();
        let (on, unknown) = toggles(&prefs.last);
        assert_eq!(
            (on, unknown),
            (only(Genre::DeepHouse), vec!["nosuch".to_string()])
        );
        assert_eq!(toggles(&prefs.presets[0].genres).1, ["nosuch2"]);
        // 知らない名前だけなら全部 OFF (= 全ジャンル)
        assert_eq!(
            toggles(&[GenreId::new("nosuch")]).0,
            vec![false; GENRES.len()]
        );
        for bad in ["last: [", "\u{0}\u{1}", "- 1\n- 2", "presets: 3"] {
            std::fs::write(&p, bad).unwrap();
            assert!(read(&p).is_err(), "{bad:?}");
            // 壊れたファイルは書き直す前に写して残す
            assert_eq!(
                std::fs::read_to_string(p.with_extension("state.broken")).unwrap(),
                bad
            );
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 起動時の優先順位: --resume の状態 > --genre > ファイルの last > 全部
    #[test]
    fn startup_priority() {
        let all = vec![true; GENRES.len()];
        let file = GenrePrefs {
            last: ids(&only(Genre::Chiptune)),
            ..GenrePrefs::default()
        };
        let arg = ids(&only(Genre::Eurobeat));
        let res = ids(&only(Genre::Psytrance));
        assert_eq!(startup(None, &[], None), all);
        assert_eq!(startup(None, &[], Some(&file)), only(Genre::Chiptune));
        assert_eq!(startup(None, &arg, Some(&file)), only(Genre::Eurobeat));
        assert_eq!(
            startup(Some(&res), &arg, Some(&file)),
            only(Genre::Psytrance)
        );
        // 前回の状態が「全部」(空) なら引数より優先して全部
        assert_eq!(startup(Some(&[]), &arg, Some(&file)), all);
    }
}
