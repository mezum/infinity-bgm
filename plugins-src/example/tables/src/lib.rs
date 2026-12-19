//! 第三者向けの見本: 表を書くだけのオシレータ (`type: example/tables/organ`)。シンセの差し込み口 (`osc`・`osc2`・`sub`) に差す。
//! ポート・声・ユニゾン・4 倍の出力・位置の均しは SDK の [`TableOsc`] が済ませるので、書くのは表 (倍音の振幅) だけ。
//!
//! 表 `organ`: ドローバーオルガン風。位置 0 は 8' だけ (サイン)、位置 1 は 8'・4'・2 2/3'・2'・1 3/5'・1' を全部引いた音。

use ibgm_sdk::Registry;
use ibgm_sdk::wt::{FRAMES, Table, TableOsc};

static ORGAN: TableOsc = TableOsc::new("example/tables/organ", &[("organ", organ)]);

pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_node(&ORGAN)
}

ibgm_sdk::export_plugin!(register);

/// ドローバーの倍音 (1・2・3・4・5・8 本目)
const BARS: [usize; 6] = [1, 2, 3, 4, 5, 8];

fn organ() -> Table {
    Table::from_harmonics(FRAMES, |f, h| {
        let x = f as f32 / (FRAMES - 1) as f32;
        for (i, k) in BARS.iter().enumerate() {
            // 8' はいつも全開、ほかは位置に合わせて順に引き出す
            let level = if i == 0 {
                1.0
            } else {
                (x * 5.0 - (i - 1) as f32).clamp(0.0, 1.0)
            };
            h[k - 1] = (level, 0.0);
        }
    })
}
