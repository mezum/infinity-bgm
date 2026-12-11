//! 前回の続きから再開するための状態ファイル (`<保存先>/resume.state`、中身は YAML)。
//! GUI が数秒ごとに書き、`--resume` で読む (自動更新の `live` コマンドが再起動のときに付ける)

use crate::score::Genre;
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
    /// 有効なジャンル (空なら全部)
    pub genres: Vec<Genre>,
    /// 明るさの設定 (-2〜2、None = おまかせ)
    pub mood: Option<i8>,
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
        }
    }
}

pub fn path(save_dir: &Path) -> PathBuf {
    save_dir.join(FILE)
}

/// 書く。一時ファイルに書いてから置き換えるので、途中で落ちても前の内容か新しい内容のどちらかが残る
pub fn write(path: &Path, st: &ResumeState) -> Result<(), String> {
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
            genres: vec![Genre::House, Genre::Trance],
            mood: Some(-1),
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
    fn broken_or_missing_file_is_an_error_not_a_panic() {
        let d = tmp_dir("bad");
        let p = path(&d);
        assert!(read(&p).is_err());
        std::fs::create_dir_all(&d).unwrap();
        for bad in [
            "volume: [",
            "\u{0}\u{1}",
            "genres: [nosuchgenre]",
            "- 1\n- 2",
        ] {
            std::fs::write(&p, bad).unwrap();
            assert!(read(&p).is_err(), "{bad:?}");
        }
        // 足りない項目は既定値、範囲外は収める
        std::fs::write(&p, "volume: 7\nposition: -3\nmood: 9\nunknown_field: 1\n").unwrap();
        let st = read(&p).unwrap();
        assert_eq!((st.volume, st.position, st.mood), (1.0, 0.0, Some(2)));
        assert_eq!(st.score, None);
        // 空のファイル (書いている途中で落ちた古い形式など) は既定値かエラー。どちらでも落ちない
        std::fs::write(&p, "").unwrap();
        let _ = read(&p);
        let _ = std::fs::remove_dir_all(&d);
    }
}
