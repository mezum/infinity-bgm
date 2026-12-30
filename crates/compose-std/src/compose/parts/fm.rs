//! fm4 (4 オペレータ FM の音源プラグイン) の音色。j-core から上げた部品 (2026-12、docs/sound_issues_plan.md の P2)。
//! 使うジャンル: j-core (`fm_epiano`〜`fm_square_lead` の 12 個。値は j-core にあった時のまま)。
//! future-bass の kawaii 型の曲 (`fm_marimba_cut` = 余韻を短くした `fm_marimba`)。
//! 後ろの 5 個 (`fm_donk_bass` など、issue #30 の 4 番) はまだどのジャンルにも割り当てていない (「残りの音源」の段で使う)。
//! 値の根拠は docs/sound_issues_plan.md 8 章の P2。ここを変えると使っているジャンルの曲が変わる

use crate::score::Instrument;

/// fm4 の音源。`params` は `名前: 値` を「,」で区切った並び (YAML の 1 行の写像と同じ書き方。YAML の読み手は通さない。
/// 数は f64 で読んで f32 に、数でない値は選択肢の文字列)
pub fn fm(params: &str) -> Instrument {
    use ibgm_sdk::Value::{Num, Text};
    let items: Vec<(&str, ibgm_sdk::Value)> = params
        .split(',')
        .map(|kv| {
            let (k, v) = kv.split_once(':').expect("fm4 の値は `名前: 値`");
            let v = v.trim();
            (
                k.trim(),
                v.parse::<f64>()
                    .map_or_else(|_| Text(v.into()), |x| Num(x as f32)),
            )
        })
        .collect();
    Instrument::plugin("fm4", &items)
}

/// FM エレピ (DX のエレピ風): (高い比率のティン → 胴) + (胴の倍音)。高い音はキースケールで柔らかく
pub fn fm_epiano() -> Instrument {
    fm("algo: 5, voices: 8, key_scale: 0.5, \
        op1_ratio: 14, op1_level: 0.22, op1_attack: 0.001, op1_decay: 0.35, op1_sustain: 0, op1_release: 0.2, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 2.8, op2_sustain: 0.15, op2_release: 0.5, \
        op3_ratio: 1, op3_level: 0.4, op3_attack: 0.001, op3_decay: 1.2, op3_sustain: 0.1, op3_release: 0.4, \
        op4_ratio: 1, op4_level: 0.8, op4_attack: 0.001, op4_decay: 2.4, op4_sustain: 0.2, op4_release: 0.5")
}

/// FM ベル: 非整数の比率で金属的な倍音。余韻は長め、高い音はキースケールで丸める
pub fn fm_bell() -> Instrument {
    fm("algo: 5, voices: 6, key_scale: 0.6, \
        op1_ratio: 3.5, op1_level: 0.45, op1_attack: 0.001, op1_decay: 1.2, op1_sustain: 0, op1_release: 0.6, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 2.0, op2_sustain: 0, op2_release: 0.8, \
        op3_ratio: 7.07, op3_level: 0.2, op3_attack: 0.001, op3_decay: 0.6, op3_sustain: 0, op3_release: 0.3, \
        op4_ratio: 2, op4_level: 0.45, op4_attack: 0.001, op4_decay: 1.0, op4_sustain: 0, op4_release: 0.4")
}

/// FM ベース: フィードバックで鋸歯に近い芯 + 音の頭だけ明るい (変調の包絡が速く落ちる)。下にサインの 1 オクターブ下
pub fn fm_bass() -> Instrument {
    fm("algo: 5, voices: 2, feedback: 0.45, \
        op1_ratio: 1, op1_level: 0.55, op1_attack: 0.001, op1_decay: 0.18, op1_sustain: 0.2, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 0.9, op2_attack: 0.001, op2_decay: 0.6, op2_sustain: 0.8, op2_release: 0.04, \
        op3_ratio: 1, op3_level: 0, \
        op4_ratio: 0.5, op4_level: 0.6, op4_attack: 0.001, op4_decay: 1, op4_sustain: 1, op4_release: 0.04")
}

/// FM ブラス: 変調がキャリアより少し遅く立ち上がって明るくなる (吹き込み)。2 対を僅かにずらして厚く (対の中は同じ比率。
/// 対の中でずらすと差の周波数 (数十 Hz) の側帯波が出る)
pub fn fm_brass() -> Instrument {
    fm("algo: 5, voices: 6, feedback: 0.3, key_scale: 0.3, \
        op1_ratio: 1, op1_level: 0.5, op1_attack: 0.03, op1_decay: 0.3, op1_sustain: 0.55, op1_release: 0.12, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.008, op2_decay: 0.5, op2_sustain: 0.85, op2_release: 0.12, \
        op3_ratio: 1.004, op3_level: 0.45, op3_attack: 0.035, op3_decay: 0.3, op3_sustain: 0.5, op3_release: 0.12, \
        op4_ratio: 1.004, op4_level: 0.9, op4_attack: 0.01, op4_decay: 0.5, op4_sustain: 0.85, op4_release: 0.12")
}

/// FM リード: ((フィードバックの鋸歯 → 2 倍) + 1 倍) → キャリア。明るく芯があり、ビブラートを浅く
pub fn fm_lead() -> Instrument {
    fm(
        "algo: 4, voices: 2, feedback: 0.55, key_scale: 0.3, vib_depth: 0.12, vib_rate: 5.5, \
        op1_ratio: 1, op1_level: 0.5, op1_attack: 0.002, op1_decay: 0.4, op1_sustain: 0.6, op1_release: 0.15, \
        op2_ratio: 2, op2_level: 0.3, op2_attack: 0.002, op2_decay: 0.3, op2_sustain: 0.5, op2_release: 0.15, \
        op3_ratio: 1, op3_level: 0.3, op3_attack: 0.002, op3_decay: 0.5, op3_sustain: 0.6, op3_release: 0.15, \
        op4_ratio: 1, op4_level: 1, op4_attack: 0.003, op4_decay: 0.6, op4_sustain: 0.85, op4_release: 0.15",
    )
}

/// DX のソリッドベース: (帰還の鋸歯 → 胴) + (比 2 の短い打撃 → 頭のアタック)。頭が硬く、すぐ落ち着く
pub fn fm_bass_slap() -> Instrument {
    fm("algo: 5, voices: 2, feedback: 0.6, \
        op1_ratio: 1, op1_level: 0.5, op1_attack: 0.001, op1_decay: 0.08, op1_sustain: 0.15, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 0.5, op2_sustain: 0.7, op2_release: 0.04, \
        op3_ratio: 2, op3_level: 0.5, op3_attack: 0.001, op3_decay: 0.08, op3_sustain: 0, op3_release: 0.03, \
        op4_ratio: 1, op4_level: 0.5, op4_attack: 0.001, op4_decay: 0.25, op4_sustain: 0.4, op4_release: 0.04")
}

/// 丸いベース: 浅い変調の胴 + 1 オクターブ下のサイン + 薄い 2 倍 (オルガン寄りの太さ。鋸歯のざらつきは少ない)
pub fn fm_bass_round() -> Instrument {
    fm("algo: 7, voices: 2, feedback: 0.2, \
        op1_ratio: 1, op1_level: 0.3, op1_attack: 0.001, op1_decay: 0.3, op1_sustain: 0.35, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 0.9, op2_attack: 0.001, op2_decay: 0.6, op2_sustain: 0.85, op2_release: 0.04, \
        op3_ratio: 0.5, op3_level: 0.6, op3_attack: 0.001, op3_decay: 1, op3_sustain: 1, op3_release: 0.04, \
        op4_ratio: 2, op4_level: 0.15, op4_attack: 0.001, op4_decay: 0.3, op4_sustain: 0.5, op4_release: 0.04")
}

/// FM ストリングス: 帰還の鋸歯を浅く掛けた 2 対を 10 セント弱ずらし、少し遅い立ち上がり + ビブラート
/// (8 分のスタブでも頭が聞こえる長さ)
pub fn fm_strings() -> Instrument {
    // リリースは 16 分 (175 BPM で 86 ms) より短く: 長いと前の和音の余韻が次のアタックと重なって濁る
    fm(
        "algo: 5, voices: 6, feedback: 0.35, key_scale: 0.3, vib_depth: 0.08, vib_rate: 5, \
        op1_ratio: 1, op1_level: 0.35, op1_attack: 0.05, op1_decay: 0.5, op1_sustain: 0.7, op1_release: 0.06, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.03, op2_decay: 0.6, op2_sustain: 0.9, op2_release: 0.06, \
        op3_ratio: 1.005, op3_level: 0.3, op3_attack: 0.06, op3_decay: 0.5, op3_sustain: 0.7, op3_release: 0.06, \
        op4_ratio: 1.005, op4_level: 0.9, op4_attack: 0.035, op4_decay: 0.6, op4_sustain: 0.9, op4_release: 0.06",
    )
}

/// FM オルガン: 4 つともキャリア (比 1・2・3・4 の加算。ドローバー風)。立ち上がりと切れが速い
pub fn fm_organ() -> Instrument {
    fm("algo: 8, voices: 6, \
        op1_ratio: 1, op1_level: 0.8, op1_attack: 0.003, op1_decay: 1, op1_sustain: 1, op1_release: 0.06, \
        op2_ratio: 2, op2_level: 0.55, op2_attack: 0.003, op2_decay: 1, op2_sustain: 1, op2_release: 0.06, \
        op3_ratio: 3, op3_level: 0.3, op3_attack: 0.003, op3_decay: 1, op3_sustain: 1, op3_release: 0.06, \
        op4_ratio: 4, op4_level: 0.2, op4_attack: 0.002, op4_decay: 0.15, op4_sustain: 0.4, op4_release: 0.05")
}

/// FM マリンバ: 比 4 の短い打撃で頭を硬く + 比 4 の倍音 (木琴の第 2 部分音) を短く。余韻は短め、高い音はキースケールで丸める
pub fn fm_marimba() -> Instrument {
    fm("algo: 5, voices: 6, key_scale: 0.6, \
        op1_ratio: 4, op1_level: 0.45, op1_attack: 0.001, op1_decay: 0.05, op1_sustain: 0, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 0.7, op2_sustain: 0, op2_release: 0.3, \
        op3_ratio: 1, op3_level: 0, \
        op4_ratio: 4, op4_level: 0.18, op4_attack: 0.001, op4_decay: 0.08, op4_sustain: 0, op4_release: 0.05")
}

/// [`fm_marimba`] の余韻を、離したらすぐ切れるように短くしたもの (future-bass の kawaii 型)
pub fn fm_marimba_cut() -> Instrument {
    let mut i = fm_marimba();
    if let Instrument::Plugin(x) = &mut i {
        for v in x.params.0.iter_mut().filter(|v| v.0 == "op2_release") {
            v.1 = ibgm_sdk::Value::Num(0.05);
        }
    }
    i
}

/// 明るい FM エレピ (DX のエレピのティンを強く長く): `fm_epiano` の比 14 の変調を深く長く、胴の倍音を少し足す
pub fn fm_epiano_bright() -> Instrument {
    fm("algo: 5, voices: 8, key_scale: 0.5, \
        op1_ratio: 14, op1_level: 0.35, op1_attack: 0.001, op1_decay: 0.6, op1_sustain: 0, op1_release: 0.2, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 2.4, op2_sustain: 0.15, op2_release: 0.5, \
        op3_ratio: 1, op3_level: 0.5, op3_attack: 0.001, op3_decay: 1.2, op3_sustain: 0.15, op3_release: 0.4, \
        op4_ratio: 1, op4_level: 0.8, op4_attack: 0.001, op4_decay: 2.4, op4_sustain: 0.2, op4_release: 0.5")
}

/// 矩形に近い FM リード: 変調を全部 2 倍 (偶数倍) にして奇数倍音だけにする (帰還の鋸歯も 2 倍の上なので奇数のまま)。
/// `fm_lead` より中域が細く鼻にかかった音
pub fn fm_square_lead() -> Instrument {
    fm(
        "algo: 4, voices: 2, feedback: 0.25, key_scale: 0.3, vib_depth: 0.12, vib_rate: 5.5, \
        op1_ratio: 2, op1_level: 0.3, op1_attack: 0.002, op1_decay: 0.4, op1_sustain: 0.6, op1_release: 0.15, \
        op2_ratio: 2, op2_level: 0.45, op2_attack: 0.002, op2_decay: 0.3, op2_sustain: 0.7, op2_release: 0.15, \
        op3_ratio: 2, op3_level: 0.15, op3_attack: 0.002, op3_decay: 0.5, op3_sustain: 0.6, op3_release: 0.15, \
        op4_ratio: 1, op4_level: 1, op4_attack: 0.003, op4_decay: 0.6, op4_sustain: 0.85, op4_release: 0.15",
    )
}

// ---------------------------------------------------------------------------
// issue #30 の 4 番の音色 (拡張した fm4 の波形・パン・デチューン・フィルタを使う)。
// fm4 のレベル 1 の変調は 2π ラジアン (変調指数 I ≒ 6.3 × レベル × ベロシティ)。値の根拠は docs/sound_issues_plan.md 8 章の P2
// ---------------------------------------------------------------------------

/// ドンクベース (ハードハウス・ハードバウンスの「ドンッ」): 比 3 の変調を頭だけ深く掛けた 2 オペレータの打撃 + 同じ音高の素直な胴。
/// ローパスのエンベロープで頭を通し、すぐ暗い胴へ落とす。短く切れる
pub fn fm_donk_bass() -> Instrument {
    fm("algo: 5, voices: 2, \
        op1_ratio: 3, op1_level: 0.7, op1_attack: 0.001, op1_decay: 0.07, op1_sustain: 0.04, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.002, op2_decay: 0.35, op2_sustain: 0.25, op2_release: 0.06, \
        op3_ratio: 1, op3_level: 0.15, op3_attack: 0.001, op3_decay: 0.2, op3_sustain: 0.1, op3_release: 0.05, \
        op4_ratio: 1, op4_level: 0.5, op4_attack: 0.002, op4_decay: 0.5, op4_sustain: 0.4, op4_release: 0.06, \
        filter_mode: lp, filter_cutoff: 260, filter_reso: 0.3, filter_env: 3.5, filter_attack: 0.001, \
        filter_decay: 0.12, filter_sustain: 0, filter_release: 0.06, filter_key: 0.5")
}

/// ディーププラック (ディープハウスのコードの撥弦): 変調の包絡が音量より速く落ちる (自然な撥弦と同じく、減衰につれて暗くなる)。
/// 2 対を左右に分け、片側を 7 セント上げて広げる。キャリアは三角波で、胴に奇数倍音を少し足す
pub fn fm_deep_pluck() -> Instrument {
    fm("algo: 5, voices: 8, key_scale: 0.4, \
        op1_ratio: 1, op1_level: 0.4, op1_attack: 0.001, op1_decay: 0.15, op1_sustain: 0, op1_release: 0.1, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 0.7, op2_sustain: 0, op2_release: 0.25, op2_pan: -0.4, \
        op2_wave: triangle, \
        op3_ratio: 2, op3_level: 0.25, op3_attack: 0.001, op3_decay: 0.1, op3_sustain: 0, op3_release: 0.1, \
        op4_ratio: 1, op4_level: 0.9, op4_attack: 0.001, op4_decay: 0.6, op4_sustain: 0, op4_release: 0.25, op4_pan: 0.4, \
        op4_detune: 7, \
        filter_mode: lp, filter_cutoff: 900, filter_reso: 0.2, filter_env: 2, filter_attack: 0.001, \
        filter_decay: 0.25, filter_sustain: 0, filter_release: 0.2, filter_key: 0.5")
}

/// クリスタルベル: Chowning のベル (キャリア : 変調 = 1 : 1.4、変調指数は打った瞬間が最大で音量より速く 0 へ) を芯に、
/// 1 オクターブ上の対 (変調は非整数の 3.5) を短く重ねてガラスの粒立ちにする。2 対は左右に少し分け、余韻は長く
pub fn fm_crystal_bell() -> Instrument {
    fm("algo: 5, voices: 8, key_scale: 0.5, \
        op1_ratio: 1.4, op1_level: 0.9, op1_attack: 0.001, op1_decay: 1.5, op1_sustain: 0, op1_release: 1.5, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 4, op2_sustain: 0, op2_release: 2.5, op2_pan: -0.25, \
        op3_ratio: 3.5, op3_level: 0.35, op3_attack: 0.001, op3_decay: 0.4, op3_sustain: 0, op3_release: 0.4, \
        op4_ratio: 2, op4_level: 0.45, op4_attack: 0.001, op4_decay: 1.2, op4_sustain: 0, op4_release: 1.2, op4_pan: 0.25, \
        op4_detune: 4")
}

/// ハードリード (サイケトランス・テクノの硬い主旋律): 帰還で鋸歯に近い op1 → 鋸歯の op2 と、比 2 → 鋸歯の op4 (12 セント上) の
/// 2 対を左右へ。ローパスは開き気味で、頭だけ 1 オクターブ明るく。ビブラートは浅く
pub fn fm_hard_lead() -> Instrument {
    fm(
        "algo: 5, voices: 2, feedback: 0.6, key_scale: 0.3, vib_depth: 0.1, vib_rate: 5.5, \
        op1_ratio: 1, op1_level: 0.3, op1_attack: 0.002, op1_decay: 0.3, op1_sustain: 0.6, op1_release: 0.15, \
        op2_ratio: 1, op2_level: 0.8, op2_attack: 0.002, op2_decay: 0.6, op2_sustain: 0.85, op2_release: 0.15, op2_pan: -0.3, \
        op2_wave: saw, \
        op3_ratio: 2, op3_level: 0.2, op3_attack: 0.002, op3_decay: 0.3, op3_sustain: 0.5, op3_release: 0.15, \
        op4_ratio: 1, op4_level: 0.8, op4_attack: 0.002, op4_decay: 0.6, op4_sustain: 0.85, op4_release: 0.15, op4_pan: 0.3, \
        op4_wave: saw, op4_detune: 12, \
        filter_mode: lp, filter_cutoff: 3500, filter_reso: 0.25, filter_env: 1, filter_attack: 0.002, \
        filter_decay: 0.3, filter_sustain: 0.3, filter_release: 0.15, filter_key: 0.3",
    )
}

/// メタリックスタブ (テクノの金属的な和音の一撃): 1 つの変調 (比 √2 の非整数、帰還あり) で、比 1・1.41・2.76 のキャリア 3 つを
/// 同時に揺らす (algo 6)。側帯波が倍音に乗らず金属的。キャリアを左・中央・右に置き、ハイパスで胴の濁りを切る。短く切れる
pub fn fm_metallic_stab() -> Instrument {
    fm("algo: 6, voices: 6, feedback: 0.3, key_scale: 0.4, \
        op1_ratio: 1.41, op1_level: 0.6, op1_attack: 0.001, op1_decay: 0.12, op1_sustain: 0.1, op1_release: 0.08, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 0.3, op2_sustain: 0, op2_release: 0.1, \
        op3_ratio: 1.41, op3_level: 0.7, op3_attack: 0.001, op3_decay: 0.25, op3_sustain: 0, op3_release: 0.1, op3_pan: -0.6, \
        op4_ratio: 2.76, op4_level: 0.5, op4_attack: 0.001, op4_decay: 0.18, op4_sustain: 0, op4_release: 0.08, op4_pan: 0.6, \
        filter_mode: hp, filter_cutoff: 250, filter_reso: 0.1, filter_key: 0.5")
}
