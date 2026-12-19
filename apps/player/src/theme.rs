//! 画面のテーマ (システムに従う / ライト / ダーク)。色の表 [`Palette`] と、選択の保存 (`<保存先>/settings.state`、中身は YAML)。
//! 表は docs/gui.md の「テーマ」に値つきで写してある (Web 版が同じ色を使う)。変えたら両方を直す

use anti_webui::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// テーマの選び方。既定はダーク (テーマを選べるようになる前の見た目。配信の切り抜きの色を変えないため)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    /// OS の設定に従う (動いている間に変わったら追従する)
    System,
    Light,
    #[default]
    Dark,
}

impl ThemeMode {
    pub const ALL: [(ThemeMode, &'static str); 3] = [
        (ThemeMode::System, "システムに従う"),
        (ThemeMode::Light, "ライト"),
        (ThemeMode::Dark, "ダーク"),
    ];

    /// ダークで表示するか。System は OS に聞く (分からなければダーク)
    pub fn dark(self) -> bool {
        match self {
            ThemeMode::System => system_dark().unwrap_or(true),
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        }
    }
}

/// 画面の色の表。`ui` は部品 (AntiWebUI のウィジェット) の色、ほかはこのアプリが自分で塗る所の色。
/// ライトとダークで同じ役割の名前を持つ
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub ui: Theme,
    /// 波形の背景 (拡大波形・全体波形)
    pub wave_bg: Color,
    /// 拡大波形: 全体のピーク / 低域のピーク
    pub wave_peak: Color,
    pub wave_low: Color,
    /// 拡大波形: 小節線・拍の目盛り
    pub wave_grid: Color,
    /// セクション (フレーズ) の頭の線
    pub wave_section: Color,
    /// 再生ヘッド (拡大波形の中央・全体波形の現在位置)
    pub playhead: Color,
    /// 拡大波形の A / B の文字
    pub wave_label: Color,
    /// 拡大波形の案内の文字 (シークできないとき)
    pub wave_hint: Color,
    /// 全体波形の形
    pub overview: Color,
    /// Shift で飛ぶ先の線
    pub seek_hover: Color,
    /// CUE の色 (A: OUT / END、B: IN) と、その札の文字
    pub cue: [Color; 2],
    pub cue_text: Color,
    /// 進行バー・メーターの地
    pub bar_bg: Color,
    /// メーター: peak (外側) / RMS (内側)
    pub meter_peak: Color,
    pub meter_rms: Color,
    /// 次の曲の進み: 作曲中 / 描画中
    pub next_compose: Color,
    pub next_render: Color,
}

/// ダーク (テーマを選べるようになる前と同じ色)
pub const DARK: Palette = Palette {
    ui: Theme::dark(),
    wave_bg: rgb(0x0d1117),
    wave_peak: rgb(0x2f81f7),
    wave_low: rgb(0xf0883e),
    wave_grid: rgba(0xffffffa0),
    wave_section: rgb(0xd29922),
    playhead: rgb(0xffffff),
    wave_label: rgb(0xe6edf3),
    wave_hint: rgb(0x8b949e),
    overview: rgb(0x6e7681),
    seek_hover: rgb(0x58a6ff),
    cue: [rgb(0xf85149), rgb(0x3fb950)],
    cue_text: rgb(0x0d1117),
    bar_bg: rgb(0x262c36),
    meter_peak: rgb(0x1f6f3a),
    meter_rms: rgb(0x3fb950),
    next_compose: rgb(0xf0883e),
    next_render: rgb(0x8957e5),
};

/// ライト。波形はページと同じ明るい地に濃い色 (細い線と小さい文字が読めるように、ダークの色を暗くしたもの)
pub const LIGHT: Palette = Palette {
    ui: Theme::light(),
    wave_bg: rgb(0xf6f8fa),
    wave_peak: rgb(0x0969da),
    wave_low: rgb(0xf0883e),
    wave_grid: rgba(0x1f2328a0),
    wave_section: rgb(0x9a6700),
    playhead: rgb(0x1f2328),
    wave_label: rgb(0x1f2328),
    wave_hint: rgb(0x59636e),
    overview: rgb(0x8c959f),
    seek_hover: rgb(0x0969da),
    cue: [rgb(0xcf222e), rgb(0x1a7f37)],
    cue_text: rgb(0xffffff),
    bar_bg: rgb(0xd1d9e0),
    meter_peak: rgb(0x8ddb8c),
    meter_rms: rgb(0x1a7f37),
    next_compose: rgb(0xbc4c00),
    next_render: rgb(0x8250df),
};

/// いまの色の表。部品のテーマ (signal) を読むので、`dyn_style` の中で読めばテーマの切り替えに追従する
pub fn pal() -> &'static Palette {
    if theme() == LIGHT.ui { &LIGHT } else { &DARK }
}

/// 色の表を切り替える
pub fn apply(dark: bool) {
    let ui = if dark { DARK.ui } else { LIGHT.ui };
    if theme() != ui {
        set_theme(ui);
    }
}

/// OS がダークか (分からなければ None)。外のコマンドを呼ぶので数 ms かかる (UI のスレッドで繰り返し呼ばない)
pub fn system_dark() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        // ダークなら "Dark" を出す。ライトでは項目が無くて失敗する
        let out = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim() == "Dark")
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // AppsUseLightTheme が 0 ならダーク。CREATE_NO_WINDOW: GUI のアプリからコンソールの窓を出さない
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout);
        out.status
            .success()
            .then(|| s.contains("0x0") && !s.contains("0x1"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

/// 画面の設定の保存 (いまはテーマだけ)。項目の無い・壊れたファイルは既定値
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
}

/// ファイルの名前 (.yaml にしないのは「譜面を開く」と再開の履歴に混ぜないため)
pub const FILE: &str = "settings.state";

pub fn path(save_dir: &Path) -> PathBuf {
    save_dir.join(FILE)
}

/// 読む。無い・壊れているときは既定値 (壊れていたら警告だけ出す)
pub fn read(path: &Path) -> Settings {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Settings::default();
    };
    serde_saphyr::from_str(&text).unwrap_or_else(|e| {
        eprintln!(
            "画面の設定を読めないので既定値で始めます: {}: {e}",
            path.display()
        );
        Settings::default()
    })
}

pub fn write(path: &Path, s: &Settings) -> Result<(), String> {
    crate::resume::write(path, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_defaults() {
        let d = std::env::temp_dir().join(format!("infinity-bgm-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = path(&d);
        // 無い → ダーク (テーマを選べるようになる前の見た目)
        assert_eq!(read(&p).theme, ThemeMode::Dark);
        for m in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
            write(&p, &Settings { theme: m }).unwrap();
            assert_eq!(read(&p).theme, m);
        }
        assert!(std::fs::read_to_string(&p).unwrap().contains("theme: dark"));
        // 項目が無い・知らない値・壊れている → 既定値
        for text in ["", "other: 1\n", "theme: sepia\n", "theme: ["] {
            std::fs::write(&p, text).unwrap();
            assert_eq!(read(&p).theme, ThemeMode::Dark, "{text:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// ライトとダークで、小さい文字が地に対して読めるか (WCAG のコントラスト比 4.5:1 の目安)
    #[test]
    fn text_contrast() {
        fn lum(c: Color) -> f64 {
            let f = |v: f32| {
                let v = v as f64;
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        }
        let ratio = |a: Color, b: Color| {
            let (x, y) = (lum(a), lum(b));
            (x.max(y) + 0.05) / (x.min(y) + 0.05)
        };
        for p in [DARK, LIGHT] {
            for (name, fg, bg) in [
                ("文字", p.ui.text, p.ui.surface),
                ("薄い文字", p.ui.text_muted, p.ui.surface),
                ("エラー", p.ui.danger_text, p.ui.page),
                ("A/B", p.wave_label, p.wave_bg),
                ("案内", p.wave_hint, p.wave_bg),
            ] {
                assert!(ratio(fg, bg) >= 4.5, "{name}: {:.2}", ratio(fg, bg));
            }
        }
    }
}
