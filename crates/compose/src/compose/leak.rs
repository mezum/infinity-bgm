//! データのジャンル (docs/plugins.md 4.1.20) の YAML から、作曲の表 (`&'static` の参照で持つ) を作る。
//! 読むのは起動時に 1 回なので、読んだ値は leak して `&'static` にする。表の長さ・文字列の長さに上限を置く
//! (信頼できない入力。巨大な表で作曲が遅くならないように)

use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer};

/// 1 つの表の長さの上限
pub(crate) const MAX_LEN: usize = 64;
/// 文字列の長さの上限
pub(crate) const MAX_STR: usize = 256;

/// YAML の値 (`Own`) から `&'static` を含む値を作る
pub(crate) trait Leak: Sized {
    type Own: DeserializeOwned;
    fn leak(o: Self::Own) -> Result<Self, String>;
}

/// `#[serde(deserialize_with = "crate::compose::leak::de")]`
pub(crate) fn de<'de, D: Deserializer<'de>, T: Leak>(d: D) -> Result<T, D::Error> {
    T::leak(T::Own::deserialize(d)?).map_err(D::Error::custom)
}

/// `&'static` を含まない値はそのまま
macro_rules! plain {
    ($($t:ty),*) => {$(
        impl Leak for $t {
            type Own = $t;
            fn leak(o: $t) -> Result<$t, String> {
                Ok(o)
            }
        }
    )*};
}
plain!(f64, f32, i32, u8, u32, usize, bool);
plain!(ibgm_core::synth::DrumKind, ibgm_core::score::Scale);

/// プリセットは譜面の `preset:` と同じ引き方 (組み込みの名前か、データのプリセット)
impl Leak for ibgm_core::synth::Preset {
    type Own = ibgm_core::synth::PresetName;
    fn leak(o: Self::Own) -> Result<Self, String> {
        Ok(o.get())
    }
}

impl Leak for &'static str {
    type Own = String;
    fn leak(o: String) -> Result<Self, String> {
        if o.len() > MAX_STR {
            return Err(format!(
                "文字列が長すぎます ({} 文字。上限 {MAX_STR})",
                o.len()
            ));
        }
        Ok(Box::leak(o.into_boxed_str()))
    }
}

impl<T: Leak + 'static> Leak for &'static [T] {
    type Own = Vec<T::Own>;
    fn leak(o: Vec<T::Own>) -> Result<Self, String> {
        if o.len() > MAX_LEN {
            return Err(format!("表が長すぎます ({} 個。上限 {MAX_LEN})", o.len()));
        }
        let v: Vec<T> = o.into_iter().map(T::leak).collect::<Result<_, _>>()?;
        Ok(Box::leak(v.into_boxed_slice()))
    }
}

/// 構造体 (`ClassicSound` など) を 1 つ leak する
impl<T: DeserializeOwned + 'static> Leak for &'static T {
    type Own = T;
    fn leak(o: T) -> Result<Self, String> {
        Ok(Box::leak(Box::new(o)))
    }
}

impl<T: Leak, const N: usize> Leak for [T; N] {
    type Own = Vec<T::Own>;
    fn leak(o: Vec<T::Own>) -> Result<Self, String> {
        let n = o.len();
        let v: Vec<T> = o.into_iter().map(T::leak).collect::<Result<_, _>>()?;
        v.try_into()
            .map_err(|_| format!("{N} 個にしてください ({n} 個あります)"))
    }
}

impl<T: Leak> Leak for Option<T> {
    type Own = Option<T::Own>;
    fn leak(o: Option<T::Own>) -> Result<Self, String> {
        o.map(T::leak).transpose()
    }
}

impl<A: Leak, B: Leak> Leak for (A, B) {
    type Own = (A::Own, B::Own);
    fn leak(o: Self::Own) -> Result<Self, String> {
        Ok((A::leak(o.0)?, B::leak(o.1)?))
    }
}

impl<A: Leak, B: Leak, C: Leak> Leak for (A, B, C) {
    type Own = (A::Own, B::Own, C::Own);
    fn leak(o: Self::Own) -> Result<Self, String> {
        Ok((A::leak(o.0)?, B::leak(o.1)?, C::leak(o.2)?))
    }
}

use super::sound::{Voice, chains, lead_layers};
use super::{Part, Tease, ending, form, harmony, sound};
plain!(
    form::GapFill,
    ending::IntroKind,
    ending::OutroKind,
    form::Arc,
    form::Valley,
    Part,
    harmony::Lift,
    Tease,
    chains::Mo,
    chains::Echo,
    chains::Tex,
    sound::Motion,
    sound::Lead,
    sound::Bass,
    sound::Chords,
    sound::Arp,
    sound::Perc
);

/// 主旋律の層の表 (`SoundDef::lead_layers`): 組み込みのジャンルの名前で借りる (表は関数を持つので値では書けない)
pub(crate) fn layers<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<&'static lead_layers::Table>, D::Error> {
    let Some(n) = Option::<String>::deserialize(d)? else {
        return Ok(None);
    };
    crate::compose::genre::builtin(&n)
        .map(|g| g.sound.lead_layers)
        .ok_or_else(|| {
            D::Error::custom(format!(
                "組み込みのジャンル '{n}' がありません (lead_layers)"
            ))
        })
}

/// 上物の音色 (`TrackDef`。docs/plugins.md 4.1.20): 譜面の synth と同じ書き方の音源と、音量
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackDef {
    synth: ibgm_core::synth::SynthParams,
    volume: f32,
}

fn voice(p: ibgm_core::synth::SynthParams) -> Voice {
    Voice::Data(Box::leak(Box::new(p)))
}

/// `ClassicSound` の lead2・keys・vox
pub(crate) fn track<'de, D: Deserializer<'de>>(d: D) -> Result<(Voice, f32), D::Error> {
    let t = TrackDef::deserialize(d)?;
    Ok((voice(t.synth), t.volume))
}

/// 主旋律の替え (`SoundDef::lead_alt`): synth の並び
pub(crate) fn voices<'de, D: Deserializer<'de>>(d: D) -> Result<&'static [Voice], D::Error> {
    let v = Vec::<ibgm_core::synth::SynthParams>::deserialize(d)?;
    if v.len() > MAX_LEN {
        return Err(D::Error::custom(format!(
            "表が長すぎます ({} 個。上限 {MAX_LEN})",
            v.len()
        )));
    }
    Ok(Box::leak(v.into_iter().map(voice).collect()))
}
