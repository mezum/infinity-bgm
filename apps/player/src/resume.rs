//! 前回の続きから再開するための状態ファイル (`<保存先>/resume.state`、中身は YAML)。
//! GUI が数秒ごとに書き、`--resume` で読む (自動更新の `live` コマンドが再起動のときに付ける)

use crate::score::GenreId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// 状態ファイルの名前 (譜面の保存先に置く。拡張子を .yaml にしないのは「譜面を開く」に出さないため)
pub const FILE: &str = "resume.state";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResumeState {
    /// 音量スライダーの値 (0〜1。ミュート中も元の値)
    pub volume: f32,
    pub mute: bool,
    /// 再生中の曲の譜面 (保存したファイル)。無ければ新しい曲から始める
    pub score: Option<PathBuf>,
    /// 表示用 (どの曲か分かるように)
    pub title: String,
    /// 再生位置 (秒、曲の時間)
    pub position: f64,
    /// 固定したトランジションの種類 (None = 自動)
    pub transition: Option<String>,
    /// 有効なジャンル (登録簿の名前。空なら全部)
    pub genres: Vec<GenreId>,
    /// 明るさの設定 (-2〜2、None = おまかせ)
    pub mood: Option<i8>,
    /// 再生中だったか (止めていたら再開しても止まったまま。この項目の無い古い保存は再生中として扱う)
    pub playing: bool,
}

impl Default for ResumeState {
    fn default() -> ResumeState {
        ResumeState {
            volume: 0.8,
            mute: false,
            score: None,
            title: String::new(),
            position: 0.0,
            transition: None,
            genres: vec![],
            mood: None,
            playing: true,
        }
    }
}

pub fn path(save_dir: &Path) -> PathBuf {
    save_dir.join(FILE)
}

/// 再開する曲 `score` の前に鳴った曲の譜面 (同じ保存先で名前がそれより前の .yaml のうち最後の `n` 個、古い順)。
/// 保存の名前は日時 (UTC) + 連番なので名前順 = 鳴った順。連続再生の選び直しの履歴に使う (状態ファイルの形式は変えない)
pub fn before(score: &Path, n: usize) -> Vec<PathBuf> {
    let (Some(dir), Some(name)) = (score.parent(), score.file_name()) else {
        return vec![];
    };
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension().is_some_and(|x| x == "yaml")
                        && p.file_name().is_some_and(|f| f < name)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.split_off(v.len().saturating_sub(n))
}

/// 書く。一時ファイルに書いてから置き換えるので、途中で落ちても前の内容か新しい内容のどちらかが残る
/// (ジャンルの選び方の保存 [`crate::genre_prefs`] も使う)
pub fn write(path: &Path, st: &impl Serialize) -> Result<(), String> {
    let text = serde_saphyr::to_string(st).map_err(|e| e.to_string())?;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let tmp = path.with_extension("state.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// 読む。無い・壊れているときはエラー (呼び出し側は警告を出して普通に起動する)。値は範囲に収める
pub fn read(path: &Path) -> Result<ResumeState, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut st: ResumeState =
        serde_saphyr::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    st.volume = if st.volume.is_finite() {
        st.volume.clamp(0.0, 1.0)
    } else {
        0.8
    };
    st.position = if st.position.is_finite() {
        st.position.max(0.0)
    } else {
        0.0
    };
    st.mood = st.mood.map(|m| m.clamp(-2, 2));
    Ok(st)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("infinity-bgm-resume-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn write_then_read() {
        let d = tmp_dir("rw");
        let p = path(&d);
        let st = ResumeState {
            volume: 0.35,
            mute: true,
            score: Some(d.join("20261211-000000Z-001_Neon.yaml")),
            title: "Neon".into(),
            position: 83.5,
            transition: Some("long_mix".into()),
            genres: vec![GenreId::new("piano-house"), GenreId::new("uplifting")],
            mood: Some(-1),
            playing: false,
        };
        write(&p, &st).unwrap();
        assert_eq!(read(&p).unwrap(), st);
        // 上書きしても一時ファイルは残らない
        write(&p, &ResumeState::default()).unwrap();
        assert_eq!(read(&p).unwrap(), ResumeState::default());
        assert!(!p.with_extension("state.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scores_before_the_resumed_one() {
        let d = tmp_dir("before");
        std::fs::create_dir_all(&d).unwrap();
        for f in [
            "20261210-235959Z-998_A.yaml",
            "20261211-000000Z-999_B.yaml",
            "20261211-000001Z-000_C.yaml",
            "20261211-000002Z-001_D.yaml",
            "20261211-000003Z-002_E.yaml",
            "resume.state",
        ] {
            std::fs::write(d.join(f), "").unwrap();
        }
        let names = |v: Vec<PathBuf>| -> Vec<String> {
            v.iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(
            names(before(&d.join("20261211-000002Z-001_D.yaml"), 2)),
            ["20261211-000000Z-999_B.yaml", "20261211-000001Z-000_C.yaml"]
        );
        assert!(before(&d.join("20261210-235959Z-998_A.yaml"), 4).is_empty());
        assert!(before(&d.join("nosuchdir/x.yaml"), 4).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn broken_or_missing_file_is_an_error_not_a_panic() {
        let d = tmp_dir("bad");
        let p = path(&d);
        assert!(read(&p).is_err());
        std::fs::create_dir_all(&d).unwrap();
        for bad in ["volume: [", "\u{0}\u{1}", "- 1\n- 2"] {
            std::fs::write(&p, bad).unwrap();
            assert!(read(&p).is_err(), "{bad:?}");
        }
        // 登録簿に無いジャンル (外したプラグインのジャンルなど) も読める (GUI のトグルでは無視する)
        std::fs::write(&p, "genres: [nosuchgenre, pianohouse]\n").unwrap();
        assert_eq!(
            read(&p).unwrap().genres,
            [GenreId::new("nosuchgenre"), GenreId::new("pianohouse")]
        );
        // id をハイフン入りに揃える前の名前 (別名) で保存した状態も、新しい名前のジャンルとして選ばれる
        std::fs::write(&p, "genres: [deephouse, jcore]\n").unwrap();
        let on = crate::genre_prefs::startup(Some(&read(&p).unwrap().genres), &[], None);
        let want: Vec<bool> = crate::compose::genres()
            .iter()
            .map(|d| ["deep-house", "j-core"].contains(&d.id.as_str()))
            .collect();
        assert_eq!(on, want);
        // 足りない項目は既定値、範囲外は収める
        std::fs::write(&p, "volume: 7\nposition: -3\nmood: 9\nunknown_field: 1\n").unwrap();
        let st = read(&p).unwrap();
        assert_eq!((st.volume, st.position, st.mood), (1.0, 0.0, Some(2)));
        assert_eq!(st.score, None);
        // 再生中かの項目が無い古い保存は再生中
        assert!(st.playing);
        // 空のファイル (書いている途中で落ちた古い形式など) は既定値かエラー。どちらでも落ちない
        std::fs::write(&p, "").unwrap();
        let _ = read(&p);
        let _ = std::fs::remove_dir_all(&d);
    }
}
