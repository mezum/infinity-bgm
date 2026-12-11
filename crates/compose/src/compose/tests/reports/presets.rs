//! 追加したプリセットと同じ役割の既存の音色の比較 (docs/sound_design.md「プリセットの追加」)

use super::super::sound::{NEW_PRESETS, phrase, traits};

/// 追加したプリセットごとに、同じトラックのもう一方の候補 (既存) との違いと音量の差。
/// `cargo test --release -p ibgm-compose -- --ignored new_preset_report --nocapture`
#[test]
#[ignore]
fn new_preset_report() {
    println!(
        "| preset | 比べる音色 | RMS dB | 重心 Hz | アタック ms | 減衰 ms | 広がり |\n|---|---|---|---|---|---|---|"
    );
    for (p, down, base) in NEW_PRESETS {
        let a = traits(&phrase(p, down));
        let b = traits(&phrase(base, down));
        println!(
            "| {p} | {base} | {:.1} ({:+.1}) | {:.0} / {:.0} | {:.0} / {:.0} | {:.0} / {:.0} | {:.2} / {:.2} |",
            a.0,
            a.0 - b.0,
            a.1,
            b.1,
            a.2,
            b.2,
            a.3,
            b.3,
            a.4,
            b.4
        );
    }
}
