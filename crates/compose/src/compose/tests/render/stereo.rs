//! 曲全体を描画するステレオの広がりのテスト (stereo.rs から移した)

use super::super::common::*;
use crate::compose::public::*;

/// ステレオの広がりの回帰 (各ジャンル 1 曲): 広がり (Side / Mid) が一定以上、モノラルにしたときの RMS の低下が
/// 1.5 dB 以内、150 Hz 以下の L/R 相関 0.9 以上、L/R の RMS の差が曲全体で ±1 dB・セクション単位で ±2.5 dB 以内。
/// 主要パート (キック・ベース・リード) はモノラルで消えないよう中央 (パン 0、notepan / width / haas なし)
#[test]
fn stereo_width_and_mono() {
    use crate::fx::FxSpec;
    let mut bad = vec![];
    // 描画は共有 (`song`。`master_highs` と同じ曲)。検査は下でジャンルの順に行う
    let gs = heavy_genres();
    let jobs: Vec<(Genre, u64)> = gs.iter().map(|&g| (g, 2)).collect();
    for (g, x) in gs.into_iter().zip(songs(&jobs)) {
        let s = generate(g, 2, &Options::default());
        let x = x.stereo.unwrap();
        let id = format!("{g:?}");
        for t in &s.tracks {
            let wide = t.fx.iter().any(|f| {
                matches!(
                    f,
                    FxSpec::Notepan(_) | FxSpec::Width(_) | FxSpec::Haas(_) | FxSpec::Autopan(_)
                )
            });
            if matches!(t.name.as_str(), "kick" | "bass" | "lead" | "tri") && (t.pan != 0.0 || wide)
            {
                bad.push(format!("{id}: {} が中央にない", t.name));
            }
        }
        // 改善前 (パンが控えめ) は dance 系 -12.4〜-7.0 dB、チップチューン -26 dB
        // Eurobeat は仮に -11.0: 構成の雛形 (docs/genres/eurobeat.md 5 章) で落ちサビ (左に振った鍵盤とパッドだけの区間) が無くなり
        // -10.53 dB。表に落ちサビを戻すかの質問の答えで見直す
        let min_sm = match g {
            Genre::Chiptune => -24.0,
            Genre::Eurobeat => -11.0,
            _ => -10.5,
        };
        println!(
            "{id}: S/M {:.2} dB、モノラル化 {:.2} dB",
            x.sm_db, x.mono_db
        );
        if x.sm_db < min_sm {
            bad.push(format!("{id}: S/M {:.1} dB < {min_sm}", x.sm_db));
        }
        if x.mono_db < -1.5 {
            bad.push(format!("{id}: モノラル化 {:.2} dB", x.mono_db));
        }
        if x.corr[0] < 0.9 {
            bad.push(format!("{id}: 150 Hz 以下の相関 {:.3}", x.corr[0]));
        }
        if x.bal_db.abs() > 1.0 || x.bal_sec_db > 2.5 {
            bad.push(format!(
                "{id}: L−R {:+.2} dB、セクション最大 {:.2} dB ({})",
                x.bal_db, x.bal_sec_db, x.bal_sec
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
