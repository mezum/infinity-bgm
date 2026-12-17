//! 平らなパラメータの並び ([`ParamDesc`]) を書く・読む部品 (組み込みのエフェクト・シンセ・ドラムが共有する)。
//! パラメータの並びは譜面の書き出しの順なので、プラグインの側で変えると譜面の綴りが変わる

use crate::LfoWave;
use ibgm_sdk::{Param, ParamDesc, ParamMap};

/// 数値のパラメータの表 (名前 → 構造体のフィールド、既定値) から、`NUMS` (名前と既定値の並び) と
/// `num_mut` (並びの番号 → フィールド) を作る
#[macro_export]
macro_rules! nums {
    ($t:ty { $($name:literal => $($f:ident).+ = $d:expr),* $(,)? }) => {
        /// 数値のパラメータの名前と既定値 (この並びが [`num_mut`] の番号)
        const NUMS: &[(&str, f32)] = &[$(($name, $d)),*];

        /// 数値のパラメータ `NUMS[i]` のフィールド
        #[allow(unused_assignments)]
        fn num_mut(p: &mut $t, i: usize) -> Option<&mut f32> {
            let mut k = 0;
            $(
                if i == k {
                    return Some(&mut p.$($f).+);
                }
                k += 1;
            )*
            None
        }
    };
}
pub const fn num(name: &'static str, v: f32) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Num(v),
    }
}

pub const fn text(name: &'static str, v: &'static str) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Text(v),
    }
}

pub const fn choice(
    name: &'static str,
    d: &'static str,
    all: &'static [&'static str],
) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Choice(d, all),
    }
}

pub fn int(name: &'static str, d: i64) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Int(d),
    }
}

pub const fn flag(name: &'static str, d: bool) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Bool(d),
    }
}

/// 選択肢のパラメータの値の、`all` の中の位置
pub fn pick(m: &ParamMap, name: &str, all: &[&str]) -> Result<usize, String> {
    let s = m.text(name)?;
    all.iter()
        .position(|x| *x == s)
        .ok_or_else(|| format!("{name}: '{s}' は選べません"))
}

/// 数値のパラメータ (`nums`) を `NUMS` の並びで読む
pub fn read_nums<T>(
    m: &ParamMap,
    p: &mut T,
    nums: &[(&str, f32)],
    num_mut: fn(&mut T, usize) -> Option<&mut f32>,
) -> Result<(), String> {
    for (i, (name, _)) in nums.iter().enumerate() {
        *num_mut(p, i).expect("NUMS と同じ並び") = m.num(name)?;
    }
    Ok(())
}

/// パラメータ `wave` (LFO の波形)
pub fn wave(p: &ParamMap) -> Result<LfoWave, String> {
    let s = p.text("wave")?;
    LfoWave::from_name(s).ok_or_else(|| format!("wave '{s}' はありません"))
}
