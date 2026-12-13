//! DJ ミキサー: レンダリング済みの曲 (デッキ A / B) を DJ 風に繋ぐ。
//!
//! cpal やスレッドに依存しない決定的な処理で、オフラインでテストできる。
//! [`Dj::push`] で曲を積み、[`Dj::process`] を呼ぶと 48 kHz ステレオ (インターリーブ) が得られる。
//!
//! テンポ合わせは「拍クロック」で行う。トランジション中は A の拍を単位にした位置 x を
//! テンポ T(x) で進め、A は `a0 + x` 拍目、B は `b0 + m·(x − enter)` 拍目のサンプルを
//! 補間付きで読む (m は倍 / 半テンポ関係のときの 2 / 0.5)。両デッキの位置が同じ x から決まるので
//! 拍は常に揃い、T を A のテンポから B のテンポへ寄せるとターンテーブルの可変速と同じく
//! ピッチも一緒に変わる。トランジションが終わると B は等速 (本来のテンポ) で再生される。

use crate::compose::Link;
use crate::fx::{BandLimit, Fx, Limiter};
use crate::render::{Ctx, RenderMeta, SAMPLE_RATE, render};
use crate::score::{GenreId, Score};
use crate::stretch::{Onset, Stretcher};
use crate::synth::{FilterMode, Svf};
use ibgm_sdk::dj::{self as sdk, Automation as Auto, Bars, FADE, Fit, FxReq, Pos, ramp, smooth};
use ibgm_sdk::{ParamMap, Registry};
use std::fmt;
use std::sync::{Arc, LazyLock};

const SR: f64 = SAMPLE_RATE as f64;
/// 最終段リミッタの上限 (約 -0.3 dBFS)
pub const CEILING: f32 = 0.966;
/// 伸縮しない設定 (`--stretch off`・倍率の固定) で、重ねる間に可変速で寄せてミックスできる BPM 差の上限 (倍 / 半テンポ
/// 関係も考慮した比で)。差がそのまま音程のずれになる。伸縮するとき (既定) の重ねる繋ぎの可否は [`OVERLAP_TOLERANCE_BPM`]。
/// 伸縮するときも、A を寄せた後の差がこれを超える組は「テンポ差が大きい」として echo_out の重みを下げる。自動の作曲では、
/// 重ねる繋ぎの組は前の曲から ±3 BPM 以内 ([`Dj::next_link`]、[`crate::compose::next_genre`]、
/// [`crate::compose::OVERLAP_STEP`])。ジャンルごとのテンポ域 (120〜160 BPM) をまたぐ組の多くはこれを超える
pub const MAX_TEMPO_DIFF: f64 = 0.08;
/// 自動選択で、次の繋ぎを重ねる種類 (long_mix / filter_sweep) にする割合 ([`Dj::next_link`])。
/// 区分を決めずに全種類から選んでいたときの重なる種類の割合 (4〜5 割) に合わせる
const OVERLAP_SHARE: f64 = 0.5;
/// 同、余韻が残る種類 (echo_out / reverb_out) にする割合。残りは切る種類 (cut / scratch / roll)。
/// 重ねない種類の中の重み (余韻 1.6 + 1.4、切る 0.7 + 1.3 + 1.0) が同じなので半々
const TAIL_SHARE: f64 = 0.25;
/// オートメーションの更新間隔 (サンプル)
const CTRL: u32 = 32;
/// オートメーション値の追従係数 (約 1 ms の一次遅れ。ゲインの段差によるクリックを防ぐ)
const SMOOTH: f32 = 0.02;
/// まだ決まっていない位置 (拍)
const NEVER: f64 = 1e12;

// 音程を保ったテンポの変更 (伸縮、[`crate::stretch`])。数値の根拠は docs/tempo_stretch.md

/// DJ が使う伸縮の倍率の上限 (1 ± 5%、1 曲あたり)。ゆっくり寄せる分と開始前の速い寄せを合わせてもこの外に出ない。
/// これで埋まらないテンポ差は合わせない (重ねない繋ぎは残りの差の分だけテンポが切り替わる)。伸縮器自体は
/// [`crate::stretch::MAX_STRETCH`] (± 8%) まで対応する
pub const MAX_DJ_STRETCH: f64 = 0.05;
/// A・B をそれぞれ伸縮 (±5%) で寄せた後に残るテンポの差 (BPM、A の拍で) がこれ以内なら、重ねる繋ぎ (long_mix / filter_sweep)
/// にできる (`--stretch auto`)。残りの差は重ねる間の可変速で寄せる (音程の変化は 130 BPM で 3.3 セント以下、拍はずれない)。
/// 伸縮しない設定 (off / 倍率の固定) では今までどおり [`MAX_TEMPO_DIFF`] まで可変速で寄せる
pub const OVERLAP_TOLERANCE_BPM: f64 = 0.25;
/// 次の曲へゆっくり寄せる速さ (1 小節あたりの倍率の変化、0.1%)。テンポの弁別閾 (数 %) よりずっと小さく、
/// 8 小節かけても 0.8% にしかならない
pub const DRIFT_PER_BAR: f64 = 0.001;
/// 歩み寄りで A (今の曲) が受け持つ割合 (テンポ差の対数で)。0.5 = A と B の本来のテンポの中間で落ち合う。残りは B
/// (次の曲) が伸縮して A の実テンポに合わせて入る。どちらかが ±5% に当たれば、もう一方が多く受け持つ ([`a_share`])
pub const MEET_RATIO: f64 = 0.5;
/// ゆっくり寄せ切れていない (スキップ・次の曲が遅れて届いた) A を、繋ぎの開始のこの小節数前から速く寄せる
const RAMP_BARS: usize = 2;
/// 同、1 小節あたりの倍率の変化 (2%)
const RAMP_PER_BAR: f64 = 0.02;

/// 再生テンポの倍率 (音程を保つ伸縮) の決め方
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoMode {
    /// 次の曲と今の曲が歩み寄る (A はゆっくり寄せ、B は A に合わせて入ってゆっくり戻る。既定)
    Auto,
    /// 伸縮しない (以前と同じ PCM)
    Off,
    /// 検証用: 再生中の曲を常にこの倍率で鳴らす
    Fixed(f64),
}

/// 倍率を DJ が使う伸縮の範囲 (1 ± [`MAX_DJ_STRETCH`]) に収める
fn clamp_stretch(s: f64) -> f64 {
    s.clamp(1.0 - MAX_DJ_STRETCH, 1.0 + MAX_DJ_STRETCH)
}

/// 倍 / 半テンポ関係も含めて、テンポ tb の曲がテンポ ta に最も近く聞こえる拍の対応 (B の拍 / A の拍)
fn tempo_relation(ta: f64, tb: f64) -> f64 {
    let dist = |m: f64| (tb / m / ta).ln().abs();
    [1.0, 2.0, 0.5]
        .into_iter()
        .min_by(|x, y| dist(*x).total_cmp(&dist(*y)))
        .unwrap()
}

/// テンポ比 g (B のテンポ / A のテンポ、拍の対応込み) のとき A が寄せる先の倍率: 差の [`MEET_RATIO`] を受け持つ。
/// B の受け持ち (A の倍率 / g) が ±5% に収まらなければ A が多く受け持つ (A も ±5% まで)
fn a_share(g: f64) -> f64 {
    clamp_stretch(
        g.powf(MEET_RATIO)
            .clamp(g * (1.0 - MAX_DJ_STRETCH), g * (1.0 + MAX_DJ_STRETCH)),
    )
}

/// v を target へ最大 step だけ近づける
fn toward(v: f64, target: f64, step: f64) -> f64 {
    v + (target - v).clamp(-step, step)
}

// ---------------------------------------------------------------------------
// 曲
// ---------------------------------------------------------------------------

/// レンダリング済みの 1 曲
pub struct Song {
    pub title: String,
    pub genre: GenreId,
    pub meta: RenderMeta,
    /// インターリーブのステレオ PCM
    pub pcm: Vec<f32>,
    /// 波形表示用のデータ (GUI と共有する)
    pub wave: Arc<Waveform>,
    /// 立ち上がり ([`crate::stretch::onsets`]。伸縮でキックを二重にしない・拍をずらさないため)
    pub onsets: Vec<Onset>,
}

impl Song {
    pub fn new(title: String, genre: GenreId, meta: RenderMeta, pcm: Vec<f32>) -> Song {
        let wave = Arc::new(Waveform::new(&pcm, &meta));
        let onsets = crate::stretch::onsets(&pcm);
        Song {
            title,
            genre,
            meta,
            pcm,
            wave,
            onsets,
        }
    }

    /// 譜面を一括レンダリングする
    pub fn render(score: &Score) -> Result<Song, String> {
        let r = render(score)?;
        Ok(Song::new(score.title.clone(), score.genre, r.meta, r.pcm))
    }

    pub fn bars(&self) -> usize {
        self.meta.bars.len() - 1
    }

    pub fn secs(&self) -> f64 {
        self.meta.total_frames as f64 / SR
    }

    /// i 拍目の次の拍のフレーム位置 (最後の拍の先はテンポで外挿)
    fn next_beat_frame(&self, i: usize) -> f64 {
        let b = &self.meta.beats;
        match b.get(i + 1) {
            Some(&f) => f as f64,
            None => b[i] as f64 + 60.0 * SR / self.meta.bpm_at(b[i]),
        }
    }

    /// 拍位置 (曲頭からの 4 分音符数、小数可) → フレーム位置。曲の外側はテンポで外挿する
    pub fn frame_at_beat(&self, beat: f64) -> f64 {
        let b = &self.meta.beats;
        if b.is_empty() {
            return beat * 60.0 * SR / self.meta.bpm_at(0);
        }
        let i = (beat.max(0.0) as usize).min(b.len() - 1);
        let f0 = b[i] as f64;
        f0 + (beat - i as f64) * (self.next_beat_frame(i) - f0)
    }

    /// フレーム位置 → 拍位置 ([`frame_at_beat`](Self::frame_at_beat) の逆)
    pub fn beat_at_frame(&self, frame: f64) -> f64 {
        let b = &self.meta.beats;
        if b.is_empty() {
            return frame / (60.0 * SR / self.meta.bpm_at(0));
        }
        let i = b.partition_point(|&f| f as f64 <= frame).saturating_sub(1);
        let f0 = b[i] as f64;
        i as f64 + (frame - f0) / (self.next_beat_frame(i) - f0)
    }

    /// 小節番号 (0 始まり) の頭の拍位置
    fn bar_beat(&self, bar: usize) -> f64 {
        self.beat_at_frame(self.meta.bars[bar.min(self.bars())] as f64)
    }

    /// ミックスアウト位置 (0 始まりの小節番号): outro の頭。
    /// outro が無ければ曲末の 8〜15 小節前の 8 小節境界 (16 小節未満の曲は 4〜7 小節前の 4 小節境界)
    pub fn mix_out_bar(&self) -> usize {
        let n = self.bars();
        let k = self
            .meta
            .sections
            .iter()
            .rev()
            .find(|s| s.kind == crate::score::SectionKind::Outro)
            .map(|s| s.bar as usize - 1)
            .unwrap_or(match n {
                16.. => (n - 8) / 8 * 8,
                8.. => (n - 4) / 4 * 4,
                _ => n - 1,
            });
        k.min(n.saturating_sub(1)).max(1)
    }

    /// 最も早いトランジションの開始位置 (0 始まりの小節番号): ロングミックス (曲が 48 小節以上なら 16 小節、
    /// それ以外は 8 小節) をミックスアウト位置までに始める 8 小節境界 (作曲のセクションは 8 / 16 / 32 小節なので、
    /// A の繋ぎの始まりと終わり・B の入りがどれもフレーズの頭に揃う)。エコー系の開始 (ミックスアウトの 1 小節前) より後にはしない
    pub fn earliest_mix_bar(&self) -> usize {
        let (nb, kout) = (self.bars(), self.mix_out_bar());
        let n = if nb >= 48 { 16 } else { 8 };
        (kout.min(nb.saturating_sub(n)) / 8 * 8).min(kout - 1)
    }

    /// ミックスイン位置 (0 始まりの小節番号): setup (無ければ intro) の頭、どちらも無ければ曲頭
    pub fn mix_in_bar(&self) -> usize {
        use crate::score::SectionKind as K;
        self.meta
            .sections
            .iter()
            .find(|s| matches!(s.kind, K::Setup | K::Intro))
            .map_or(0, |s| s.bar as usize - 1)
    }

    /// ミックスイン位置から続く setup と intro の小節数 (重ねてよい長さ。無ければ曲の長さ)。
    /// これより長く重ねると B のドロップ・ヴァースが A と重なる
    pub fn mix_in_len(&self) -> usize {
        use crate::score::SectionKind as K;
        let bi = self.mix_in_bar();
        let end = self
            .meta
            .sections
            .iter()
            .filter(|s| s.bar as usize > bi)
            .find(|s| !matches!(s.kind, K::Setup | K::Intro))
            .map_or(self.bars(), |s| s.bar as usize - 1);
        end - bi
    }

    /// B が入る位置 (0 始まりの小節番号)。重ねる種類・エコー / リバーブ (余韻が B の頭に重なる) はミックスイン位置
    /// (setup の頭)。切る種類 (カット・スクラッチ・ロール) は打楽器だけの setup を飛ばして、その次のセクションの頭から
    pub fn entry_bar(&self, kind: TransitionKind) -> usize {
        self.entry_bar_by(kind.link())
    }

    fn entry_bar_by(&self, link: Link) -> usize {
        let bi = self.mix_in_bar();
        match link {
            Link::Clean => self
                .meta
                .sections
                .iter()
                .find(|s| s.kind == crate::score::SectionKind::Setup && s.bar as usize - 1 == bi)
                .map(|s| bi + s.bars as usize)
                .filter(|&b| b < self.bars())
                .unwrap_or(bi),
            _ => bi,
        }
    }

    /// 4 点エルミート補間でフレーム位置 f のサンプルを読む (曲の外は無音)
    #[inline]
    fn read(&self, f: f64) -> (f32, f32) {
        crate::stretch::read(&self.pcm, f)
    }

    /// 伸縮器 `st` で、公称位置 f を伸縮の倍率 s で読む (s = 1 で伸縮していなければ [`read`](Self::read) と同じ)
    #[inline]
    fn read_stretched(&self, st: &mut Stretcher, f: f64, s: f64) -> (f32, f32) {
        st.next(&self.pcm, &self.onsets, f, s)
    }

    /// キーの「相対長調の主音」のピッチクラス (短調系は +3 半音。[`crate::compose::class_offset`])
    fn key_class(&self, frame: u64) -> i32 {
        let k = self.meta.key_at(frame);
        (k.root.midi + crate::compose::class_offset(k.scale)).rem_euclid(12)
    }
}

/// 波形のピーク 1 点あたりのフレーム数 (約 10.7 ms)
pub const WAVE_STEP: usize = 512;

/// 曲全体の波形 (CDJ 風の表示用)。2 分半の曲で約 110 KB
#[derive(Debug, Default)]
pub struct Waveform {
    /// [`WAVE_STEP`] フレームごとの [全体のピーク, 低域 (約 150 Hz 以下) のピーク]。曲の最大ピークを 1 とする
    pub peaks: Vec<[f32; 2]>,
    pub total_frames: u64,
    /// 拍・小節頭・セクション頭のフレーム位置
    pub beats: Vec<u64>,
    pub bars: Vec<u64>,
    pub sections: Vec<u64>,
}

impl Waveform {
    pub fn new(pcm: &[f32], meta: &RenderMeta) -> Waveform {
        // 低域は 1 次ローパス 2 段 (150 Hz)
        let k = 1.0 - (-std::f32::consts::TAU * 150.0 / SR as f32).exp();
        let (mut y1, mut y2) = (0f32, 0f32);
        let mut peaks: Vec<[f32; 2]> = pcm
            .chunks(WAVE_STEP * 2)
            .map(|c| {
                c.as_chunks::<2>().0.iter().fold([0f32; 2], |p, f| {
                    let x = (f[0] + f[1]) * 0.5;
                    y1 += (x - y1) * k;
                    y2 += (y1 - y2) * k;
                    [p[0].max(f[0].abs()).max(f[1].abs()), p[1].max(y2.abs())]
                })
            })
            .collect();
        let max = peaks.iter().fold(1e-6f32, |m, p| m.max(p[0]));
        for p in &mut peaks {
            *p = p.map(|v| (v / max).min(1.0));
        }
        Waveform {
            peaks,
            total_frames: meta.total_frames,
            beats: meta.beats.clone(),
            bars: meta.bars.clone(),
            sections: meta.sections.iter().map(|s| s.start).collect(),
        }
    }

    /// フレーム範囲 [f0, f1) のピーク (曲の外は 0)
    pub fn peak(&self, f0: f64, f1: f64) -> [f32; 2] {
        let n = self.peaks.len() as f64;
        let s = WAVE_STEP as f64;
        let (i0, i1) = ((f0 / s).floor().max(0.0), (f1 / s).ceil().min(n));
        if i1 <= i0 {
            return [0.0; 2];
        }
        self.peaks[i0 as usize..i1 as usize]
            .iter()
            .fold([0f32; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])])
    }
}

// ---------------------------------------------------------------------------
// トランジションの種類
// ---------------------------------------------------------------------------

/// 曲間の繋ぎ方
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransitionKind {
    /// カットイン: 小節頭で即座に切り替える
    Cut,
    /// ロングミックス: 8〜16 小節ビートマッチしたまま 3 バンドアイソレータで帯域を入れ替える
    LongMix,
    /// フィルタスイープ: A をハイパスで細らせ、B をローパスから開く (8 小節、ビートマッチ)
    FilterSweep,
    /// エコーアウト: A にテンポ同期ディレイを掛けて切り、残響の上に B を入れる
    EchoOut,
    /// リバーブアウト: A をリバーブに沈めて切り、B を入れる
    ReverbOut,
    /// スクラッチ: A の最後の 1 小節をスクラッチ (可変速の前後再生) して B を落とす
    Scratch,
    /// ループロール: A の直前の 1 / 2 / 4 小節をループし、ループ長を半分ずつ詰めて B へ
    Roll,
}

impl TransitionKind {
    pub const ALL: [TransitionKind; 7] = [
        TransitionKind::Cut,
        TransitionKind::LongMix,
        TransitionKind::FilterSweep,
        TransitionKind::EchoOut,
        TransitionKind::ReverbOut,
        TransitionKind::Scratch,
        TransitionKind::Roll,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TransitionKind::Cut => "cut",
            TransitionKind::LongMix => "long_mix",
            TransitionKind::FilterSweep => "filter_sweep",
            TransitionKind::EchoOut => "echo_out",
            TransitionKind::ReverbOut => "reverb_out",
            TransitionKind::Scratch => "scratch",
            TransitionKind::Roll => "roll",
        }
    }

    /// `long_mix` / `long-mix` / `long` (先頭の語) のどれでも受け付ける
    pub fn parse(s: &str) -> Option<TransitionKind> {
        let s = s.replace('-', "_");
        Self::ALL
            .into_iter()
            .find(|k| k.name() == s || k.name().split('_').next() == Some(&s))
    }

    /// 名前がそのまま一致する種類
    fn from_name(s: &str) -> Option<TransitionKind> {
        Self::ALL.into_iter().find(|k| k.name() == s)
    }

    /// 繋ぎの設計図 (SDK の trait)。登録簿へ移した種類は登録簿から、残りは [`Legacy`]
    fn def(self) -> &'static dyn sdk::TransitionKind {
        match self {
            TransitionKind::FilterSweep | TransitionKind::EchoOut => registry()
                .transition(self.name())
                .expect("組み込みの繋ぎ方は登録簿にある"),
            TransitionKind::Cut => &Legacy(TransitionKind::Cut),
            TransitionKind::LongMix => &Legacy(TransitionKind::LongMix),
            TransitionKind::ReverbOut => &Legacy(TransitionKind::ReverbOut),
            TransitionKind::Scratch => &Legacy(TransitionKind::Scratch),
            TransitionKind::Roll => &Legacy(TransitionKind::Roll),
        }
    }

    /// 繋ぎの区分 (作曲で次の曲のテンポ・キーをどこまで合わせるか)
    pub fn link(self) -> Link {
        link_of(self.def().link())
    }

    /// 2 曲が重なって鳴る (テンポを寄せる) 種類か
    pub fn overlaps(self) -> bool {
        self.link() == Link::Overlap
    }
}

fn link_of(l: sdk::Link) -> Link {
    match l {
        sdk::Link::Overlap => Link::Overlap,
        sdk::Link::Tail => Link::Tail,
        sdk::Link::Clean => Link::Clean,
    }
}

/// 繋ぎ方の登録簿 (組み込みの種類 (ibgm-transitions) が先頭で、その後に本体に組み込むプラグイン)。
/// 同じ名前の二重登録はここでパニックする
pub fn registry() -> &'static Registry {
    static R: LazyLock<Registry> = LazyLock::new(|| {
        let mut r = Registry::new();
        ibgm_transitions::register(&mut r).expect("組み込みの繋ぎ方の登録");
        r
    });
    &R
}

/// まだ登録簿へ移していない組み込みの種類 (段 6 の移行の途中。移し終えたら消す)
struct Legacy(TransitionKind);

impl sdk::TransitionKind for Legacy {
    fn name(&self) -> &str {
        self.0.name()
    }
    fn label(&self) -> &str {
        match self.0 {
            TransitionKind::Cut => "カット",
            TransitionKind::LongMix => "ロングミックス",
            TransitionKind::ReverbOut => "リバーブアウト",
            TransitionKind::Scratch => "スクラッチ",
            _ => "ロール",
        }
    }
    fn link(&self) -> sdk::Link {
        match self.0 {
            TransitionKind::LongMix => sdk::Link::Overlap,
            TransitionKind::ReverbOut => sdk::Link::Tail,
            _ => sdk::Link::Clean,
        }
    }
    fn auto(&self) -> bool {
        true
    }
    fn weight(&self, f: &Fit) -> f64 {
        // 基本の重み (全種類が候補なら重なる 2 種類で 5 割弱。cut / roll は少なめ)
        let mut w = match self.0 {
            TransitionKind::Cut => 0.7,
            TransitionKind::LongMix => 3.6,
            TransitionKind::ReverbOut => 1.4,
            TransitionKind::Scratch => 1.3,
            _ => 1.0,
        };
        match self.0 {
            TransitionKind::LongMix => {
                // 倍テンポで重ねるのは控えめに
                if f.double_time {
                    w *= 0.5;
                }
                // キーが合わないと長く重ねたときに濁る
                if !f.key_ok {
                    w *= 0.6;
                }
                // 半音の間で 30 セント以上ずれると、和音が合っていてもうなりが目立つ
                if f.cents.abs() > 30.0 {
                    w *= 0.25;
                }
            }
            // テンポ差が大きいとき、エコーよりリバーブで抜く方を優先
            TransitionKind::ReverbOut if !f.tempo_ok => w *= 1.5,
            _ => {}
        }
        w
    }
    fn fallback(&self, _f: &Fit) -> &str {
        match self.0 {
            TransitionKind::LongMix => "reverb_out",
            _ => "cut",
        }
    }
    fn lens(&self, q: &Bars) -> Vec<usize> {
        match self.0 {
            TransitionKind::LongMix if q.skip => {
                if q.forced {
                    vec![8, 4]
                } else {
                    vec![4]
                }
            }
            // B の setup + intro より長くは重ねない (setup だけなら 8 小節)
            TransitionKind::LongMix if q.bars >= 48 && q.b_intro >= 16 => vec![16, 8],
            TransitionKind::LongMix => vec![8],
            // roll のループ長 (小節): 2 小節 (2 → 1 → 1/2 → … と詰める)。1 小節ループ (1 → 1/2 → …) は急に変わって聞こえるので、
            // 2 小節が取れない位置 (スキップで奇数小節から・B のセットアップが短い) だけ。`--loop-bars` の固定は最優先
            TransitionKind::Roll => q.loop_bars.into_iter().chain([2, 1]).collect(),
            _ => vec![0],
        }
    }
    fn start(&self, q: &Bars, len: usize) -> usize {
        match self.0 {
            TransitionKind::LongMix => q.mix_out.min(q.bars.saturating_sub(len)) / 8 * 8,
            TransitionKind::ReverbOut | TransitionKind::Scratch => q.mix_out - 1,
            _ => q.mix_out,
        }
    }
    fn fits(&self, q: &Bars, s: usize, n: usize) -> bool {
        match self.0 {
            TransitionKind::LongMix => s + n <= q.bars && (s <= q.mix_out || q.skip),
            TransitionKind::ReverbOut | TransitionKind::Scratch => s < q.bars,
            TransitionKind::Cut => s <= q.bars,
            // ループする区間 (開始小節からの n 小節) がフレーズ境界に揃い、ロール全体 (2n 小節) が
            // B のセットアップに収まる (B は 9 小節目の 2n 小節前から無音で走らせたことにする)
            _ => {
                let room = q.b_setup;
                s.is_multiple_of(n) && s + n <= q.bars && (room == 0 || 2 * n <= room)
            }
        }
    }
    fn span(&self, bl: f64, len: usize, overlap: f64, hold: f64) -> (f64, f64) {
        match self.0 {
            TransitionKind::Cut => (0.0, 2.0 * FADE),
            TransitionKind::LongMix => (0.0, overlap),
            TransitionKind::ReverbOut => (bl, 3.0 * bl),
            TransitionKind::Scratch => (bl, bl + 2.0 * FADE),
            _ => {
                let n: f64 = roll_phases(len.max(1), hold > 0.0)
                    .iter()
                    .map(|&(l, r)| l * r)
                    .sum();
                let enter = hold + n * bl;
                (enter, enter + 2.0 * FADE)
            }
        }
    }
    fn holds(&self) -> bool {
        self.0 == TransitionKind::Roll
    }
    fn filters(&self) -> [Option<FxReq>; 2] {
        match self.0 {
            TransitionKind::ReverbOut | TransitionKind::Roll => [Some(LEGACY_HP), None],
            _ => [None, None],
        }
    }
    fn send(&self) -> Option<FxReq> {
        (self.0 == TransitionKind::ReverbOut).then_some(FxReq {
            kind: "reverb",
            params: &[
                ("size", ibgm_sdk::Param::Num(0.92)),
                ("damp", ibgm_sdk::Param::Num(0.3)),
                ("mix", ibgm_sdk::Param::Num(0.0)),
                ("width", ibgm_sdk::Param::Num(1.0)),
            ],
        })
    }
    fn automation(&self, p: &Pos, u: &mut Auto) {
        let (x, bl) = (p.x, p.bl);
        let cut = 1.0 - ramp(x, p.enter, p.enter + FADE);
        let pr = x / p.end;
        // ベーススワップは 1 拍で
        let sw = 1.0 / p.end.max(1.0);
        match self.0 {
            TransitionKind::Cut => u.g[0] = cut,
            TransitionKind::Scratch => u.g[0] = cut * (1.0 - 0.5 * ramp(x, 0.75 * bl, bl)),
            TransitionKind::Roll => {
                u.g[0] = cut;
                u.cut[0] = 20.0 * 30f32.powf(ramp(x, p.hold, p.enter));
            }
            TransitionKind::ReverbOut => {
                let q = ramp(x, 0.0, bl);
                u.g[0] = cut;
                u.wet = q * q * REVERB_WET;
                u.cut[0] = 20.0 * 30f32.powf(q);
                u.post = 1.0 - ramp(x, p.enter + 0.5 * bl, p.end);
                u.dry = 1.0 - REVERB_DRY_CUT * q * q;
                u.g[1] *= 1.0 - REVERB_DUCK * u.post;
            }
            _ => {
                u.g[1] = smooth(ramp(pr, 0.0, 0.25));
                (u.iso, u.g[0]) = long_mix_eq(pr, sw);
            }
        }
    }
    fn band_headroom(&self) -> bool {
        self.0 == TransitionKind::LongMix
    }
    fn moves(&self) -> bool {
        matches!(self.0, TransitionKind::Scratch | TransitionKind::Roll)
    }
    fn a_pos(&self, p: &Pos) -> f64 {
        let (x, bl) = (p.x, p.bl);
        if self.0 == TransitionKind::Roll {
            // 開始小節 (次のセクションの頭) から len 小節をループ。hold 以降はループの頭を保ったまま長さを半分ずつ詰める
            let lb = p.len as f64;
            let ls = p.a0;
            if x < p.hold {
                return ls + x.rem_euclid(lb * bl);
            }
            let mut y = x - p.hold;
            for (len, rep) in roll_phases(p.len, p.hold > 0.0) {
                let len = len * bl;
                if y < len * rep {
                    return ls + y.rem_euclid(len);
                }
                y -= len * rep;
            }
            return ls + y;
        }
        if x < p.enter {
            // 掴む瞬間に速度が 1 → 0 へ飛ぶと、小節頭のアタックが 1 サンプルで止まってクリックになる。
            // 最初の GRAB 拍で等速からスクラッチの動きへ滑らかに移す
            const GRAB: f64 = 0.1;
            let w = smooth(ramp(x, 0.0, GRAB)) as f64;
            p.a0 + x * (1.0 - w) + w * scratch(x, bl)
        } else {
            p.a0 + x
        }
    }
}

/// A のデッキのハイパス (リバーブアウト・ロール)
const LEGACY_HP: FxReq = FxReq {
    kind: "filter",
    params: &[
        ("mode", ibgm_sdk::Param::Text("hp")),
        ("cutoff", ibgm_sdk::Param::Num(20.0)),
        ("reso", ibgm_sdk::Param::Num(0.25)),
    ],
};

impl fmt::Display for TransitionKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// 決まったトランジションの予定
#[derive(Debug, Clone, Copy)]
struct Plan {
    kind: TransitionKind,
    /// 開始小節 (A の 0 始まりの小節番号) とその頭のフレーム
    bar: usize,
    at: f64,
    /// 重なる種類の長さ、Roll のループ長 (小節)
    len: usize,
    /// B の拍 / A の拍 (1, 2, 0.5)
    m: f64,
    /// 指定された種類が成立せず近い種類にした場合の、指定された種類
    wanted: Option<TransitionKind>,
    /// スキップ (今すぐ繋ぐ) による予定
    skip: bool,
    /// A を寄せる先の倍率 (歩み寄り: B のテンポとの差の MEET_RATIO、[`a_share`])
    drift: f64,
}

/// 状態表示用のトランジション情報
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionInfo {
    pub kind: TransitionKind,
    /// 進行中なら true、予定なら false
    pub active: bool,
    /// 次の曲のレンダリング待ちで A をループして延長している (自動選択の roll とは別)
    pub waiting: bool,
    /// roll / 次の曲待ちのループ長 (小節)。それ以外は 0
    pub loop_bars: usize,
    /// 進行中の進捗 (0〜1)
    pub progress: f32,
    /// 予定の開始までの秒数 (進行中は 0)
    pub starts_in: f64,
    /// 指定された種類 (`--transition` / GUI) が成立せず近い種類にした場合の、指定された種類
    pub wanted: Option<TransitionKind>,
    /// スキップによるトランジション
    pub skip: bool,
}

/// 完了したトランジションの記録 (位置は [`Dj::process`] の出力フレーム数)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionRecord {
    pub kind: TransitionKind,
    pub start: u64,
    /// B が鳴り始めた位置
    pub enter: u64,
    pub end: u64,
    /// テンポ (A の開始時, B の本来)
    pub bpm: (f64, f64),
    /// 次の曲が間に合わず、ループで待ってから繋いだ (自動選択の roll とは別)
    pub waited: bool,
    /// roll のループ長 (小節)。それ以外は 0
    pub loop_bars: usize,
    /// スキップによるトランジション
    pub skip: bool,
    /// 指定された種類が成立せず近い種類にした場合の、指定された種類
    pub wanted: Option<TransitionKind>,
    /// 伸縮の倍率 (A の繋ぎの間, B の入った時)。1 = 伸縮なし
    pub stretch: (f64, f64),
}

impl TransitionRecord {
    /// 表示用の名前 (例 "roll 4 小節")
    pub fn label(&self) -> String {
        match self.loop_bars {
            0 => self.kind.name().to_string(),
            n => format!("{} {n} 小節", self.kind),
        }
    }
}

/// 波形表示用のデッキの状態 ([`Dj::view`])
#[derive(Debug, Clone)]
pub struct DeckView {
    pub wave: Arc<Waveform>,
    /// 現在位置 (曲のフレーム、小数可)。次の曲がまだ鳴っていない間は、予定どおりに進んだ場合の仮想位置
    /// (トランジションで B が入る瞬間にミックスイン点になる。曲頭より前は負)
    pub frame: f64,
    /// 見かけの再生速度 (曲のフレーム / 出力フレーム)。テンポ合わせの可変速は含み、スクラッチの前後の動きは含まない
    pub speed: f64,
    /// 位置が飛ぶ・逆行する (スクラッチ / ロール中)。表示側で位置を補間しない
    pub jumpy: bool,
    /// CUE マーカー (曲のフレーム, ラベル)
    pub cues: Vec<(f64, &'static str)>,
}

// ---------------------------------------------------------------------------
// DSP 部品
// ---------------------------------------------------------------------------

/// 3 バンドアイソレータ。低域 = LP(220 Hz)、高域 = HP(2.6 kHz)、中域 = 入力 − 低域 − 高域。
/// 全バンド 1 倍なら入力そのものに戻る (掛け始め・外し際に段差が出ない)。
#[derive(Clone, Copy)]
struct Iso {
    lo: [Svf; 2],
    hi: [Svf; 2],
}

impl Iso {
    fn new() -> Iso {
        let (mut lo, mut hi) = (Svf::default(), Svf::default());
        lo.set(220.0, 0.0, SR as f32);
        hi.set(2600.0, 0.0, SR as f32);
        Iso {
            lo: [lo; 2],
            hi: [hi; 2],
        }
    }

    #[inline]
    fn process(&mut self, x: f32, ch: usize, g: [f32; 3]) -> f32 {
        let l = self.lo[ch].process(x, FilterMode::Lp);
        let h = self.hi[ch].process(x, FilterMode::Hp);
        l * g[0] + (x - l - h) * g[1] + h * g[2]
    }
}

/// オートメーションされる値 ([`Auto`]、制御レートで目標を決める) をサンプルごとに目標 t へ追従させる
fn approach(u: &mut Auto, t: &Auto, k: f32) {
    for d in 0..2 {
        u.g[d] += (t.g[d] - u.g[d]) * k;
        u.fw[d] += (t.fw[d] - u.fw[d]) * k;
        for b in 0..3 {
            u.iso[d][b] += (t.iso[d][b] - u.iso[d][b]) * k;
        }
    }
    u.wet += (t.wet - u.wet) * k;
    u.post += (t.post - u.post) * k;
    u.dry += (t.dry - u.dry) * k;
}

const UNITY: Auto = Auto::UNITY;

/// reverb_out の音量の釣り合い (README「リバーブアウトの音量」)。
/// 残響は A の最後の拍を溜めて A 自身より大きくなり、そこへ B がフル音量で入ると繋ぎの前より数 dB 上がって
/// リミッタに当たっていた。ウェットの上限を下げ、上げる間にドライを下げ (DJ がウェットを上げながら
/// チャンネルフェーダーを下げるのと同じ)、余韻が鳴っている間は B を下げて余韻のフェードに合わせて戻す
const REVERB_WET: f32 = 0.3;
const REVERB_DRY_CUT: f32 = 0.5;
const REVERB_DUCK: f32 = 0.2;

/// 繋ぎ方が求めるデッキのエフェクトを作る (登録簿の全種類で作れることはテスト `fx_requests_resolve` で確かめる)
fn new_fx(req: &FxReq, ctx: &Ctx) -> Fx {
    let kind = crate::fx::registry()
        .effect(req.kind)
        .expect("繋ぎ方のエフェクトは登録簿にある");
    let mut p = ParamMap::defaults(kind.params());
    for (name, v) in req.params {
        if let Some(e) = p.0.iter_mut().find(|e| e.0 == *name) {
            e.1 = v.value();
        }
    }
    let mut f = Fx::from_kind(kind, &p, SR as f32).expect("繋ぎ方のエフェクト");
    f.control(ctx);
    f
}

/// ロングミックスのアイソレータ (A, B) の [低, 中, 高] の倍率。p = 進み (0〜1)、sw = 1 拍の長さ (p の単位)。
/// 入れ替えは 低 → 高 → 中 の順:
/// - 開始〜p 0.5: B は低域と中域を切り、高域を 1/4 で入る (2 曲のキック・ベースが重ならない)
/// - p 0.5 (8 小節なら 5 小節目の頭): 1 拍で低域を入れ替える (キックの受け渡し。作曲側もこの位置を前提にしている)
/// - p 0.625〜0.75: 高域を入れ替える
/// - p 0.875〜1: 中域 (メロディ) を入れ替えて終わり。メロディ同士が重なる時間を短くする。
///   A はこの時点で中域しか残っていないので、A の中域はフェーダー (戻り値の 2 つ目) で下げる
///   (2 曲が重なる間のヘッドルームもフェーダーに合わせて戻る)
fn long_mix_eq(p: f64, sw: f64) -> ([[f32; 3]; 2], f32) {
    let s = |a: f64, b: f64| smooth(ramp(p, a, b));
    let (lo, hi, mid) = (s(0.5, 0.5 + sw), s(0.625, 0.75), s(0.875, 1.0));
    (
        [[1.0 - lo, 1.0, 1.0 - hi], [lo, mid, 0.25 + 0.75 * hi]],
        1.0 - mid,
    )
}

/// 1 サンプルにエフェクトを掛け、掛かり具合 w でドライと混ぜる
#[inline]
fn fx1(f: &mut Fx, l: f32, r: f32, w: f32, ctx: &Ctx) -> (f32, f32) {
    let (mut a, mut b) = ([l], [r]);
    f.process(&mut a, &mut b, ctx);
    (l + (a[0] - l) * w, r + (b[0] - r) * w)
}

// ---------------------------------------------------------------------------
// トランジション
// ---------------------------------------------------------------------------

struct Transition {
    kind: TransitionKind,
    /// 繋ぎの設計図と、そこから先に引いておく値 (サンプルごとに呼ばないため)
    def: &'static dyn sdk::TransitionKind,
    overlaps: bool,
    moves: bool,
    band_headroom: bool,
    a: Arc<Song>,
    /// None の間は B のレンダリング待ち (Roll のループで延長する)
    b: Option<Arc<Song>>,
    /// x = 0 での A の拍位置、B が入る拍位置、B の拍 / A の拍
    a0: f64,
    b0: f64,
    m: f64,
    /// A の 1 小節の拍数
    bl: f64,
    /// B が入る x、A が消えてトランジションが終わる x (拍)
    enter: f64,
    end: f64,
    /// Roll: ループの小節数と、ループロールを始める x (それまでは loop_bars 小節のループ)
    loop_bars: usize,
    hold: f64,
    /// テンポ (A の拍 / 分): 開始時と B 合わせ
    t0: f64,
    t1: f64,
    /// 拍クロック (A の拍単位)
    x: f64,
    /// 直前の A の拍位置と、ループで飛んだときのクロスフェード (飛ぶ前の続きとのずれ, 開始 x)
    last_pa: f64,
    xf: Option<(f64, f64)>,
    /// 直近に読んだ A / B のフレーム位置 (状態表示用)
    fa: f64,
    fb: f64,
    iso: [Iso; 2],
    filt: [Option<Fx>; 2],
    fx: Option<Fx>,
    ctx: Ctx,
    au: Auto,
    target: Auto,
    n: u32,
    nudge: f64,
    start_out: u64,
    enter_out: Option<u64>,
    entered: bool,
    /// B を待った (開始時に B が無かった)
    waited: bool,
    /// 予定 ([`Plan`]) から引き継ぐ表示用の情報
    wanted: Option<TransitionKind>,
    skip: bool,
    /// 伸縮の倍率: A (繋ぎの間は一定。テンポ t0 はこれを含む) と、入った後の B (t1 はこれを含む)
    sa: f64,
    sb: f64,
    /// A / B の伸縮器 (A は再生中の曲のものを引き継ぎ、B は終わったら再生中の曲のものになる)
    st: [Stretcher; 2],
    /// B の倍率の決め方 ([`Dj::tempo`])
    mode: TempoMode,
}

impl Transition {
    #[allow(clippy::too_many_arguments)]
    fn new(
        kind: TransitionKind,
        a: Arc<Song>,
        bar: usize,
        len: usize,
        m: f64,
        b: Option<Arc<Song>>,
        pos: f64,
        dj: &Dj,
    ) -> Transition {
        let def = kind.def();
        let (a0, bl, mut enter, mut end) = span(kind, &a, bar, len);
        if def.holds() {
            // B が届くまでは決まらない ([`attach`](Self::attach) で決める)
            (enter, end) = (NEVER, NEVER);
        }
        // A のテンポは伸縮の倍率を含む (拍クロックが進む速さ。A はこの速さで、音程を保って読む)
        let sa = dj.stretch;
        let t0 = a.meta.bpm_at(a.meta.bars[bar.min(a.bars())]) * sa;
        let ctx = Ctx {
            sr: SR as f32,
            spb: (60.0 / t0 * SR) as f32,
            beat: 0.0,
            frame: 0,
        };
        let filt = def.filters().map(|r| r.map(|r| new_fx(&r, &ctx)));
        let fx = def.send().map(|r| new_fx(&r, &ctx));
        // 開始小節の頭をわずかに過ぎた位置から始まることがある (前のトランジション後は小数位置)
        let x = ((pos - a.frame_at_beat(a0)) / (60.0 * SR * sa / t0)).max(0.0);
        let mut t = Transition {
            kind,
            def,
            overlaps: def.link() == sdk::Link::Overlap,
            moves: def.moves(),
            band_headroom: def.band_headroom(),
            a,
            b: None,
            a0,
            b0: 0.0,
            m,
            bl,
            enter,
            end,
            loop_bars: len.max(1),
            hold: NEVER,
            t0,
            t1: t0,
            x,
            last_pa: a0 + x,
            xf: None,
            fa: pos,
            fb: 0.0,
            iso: [Iso::new(); 2],
            filt,
            fx,
            ctx,
            au: UNITY,
            target: UNITY,
            n: 0,
            nudge: dj.nudge,
            start_out: dj.out,
            enter_out: None,
            entered: false,
            waited: b.is_none(),
            wanted: None,
            skip: dj.skip,
            sa,
            sb: 1.0,
            st: Default::default(),
            mode: dj.tempo,
        };
        if let Some(b) = b {
            t.attach(b);
        }
        t
    }

    /// B を割り当てる (Roll で待っていた場合は、次のループの頭から、待ちで聞かせた長さの半分からロールを始める)
    fn attach(&mut self, b: Arc<Song>) {
        let bi = b.entry_bar(self.kind);
        self.b0 = b.bar_beat(bi);
        let tb = b.meta.bpm_at(b.meta.bars[bi]);
        // 歩み寄り: B は A の実テンポへ ±5% の範囲で寄せて入り (A が寄せ切れていなければその分も受け持つ)、終わった後は
        // ゆっくり (DRIFT_PER_BAR) 元のテンポへ戻す。重ねる種類で残る差は重ねる間に可変速で寄せ、重ねない種類では
        // 切り替えの瞬間に変わる。伸縮しない設定では今までどおり B は伸縮しない
        self.sb = match self.mode {
            TempoMode::Auto => {
                let m = if self.overlaps {
                    self.m
                } else {
                    tempo_relation(self.t0, tb)
                };
                clamp_stretch(m * self.t0 / tb)
            }
            _ => 1.0,
        };
        self.t1 = tb * self.sb / self.m;
        if self.def.holds() {
            // 待っていれば (開始を過ぎていれば) 次のループの頭から
            let ll = self.loop_bars as f64 * self.bl;
            self.hold = if self.x <= 0.0 {
                0.0
            } else {
                ((self.x / ll).floor() + 1.0) * ll
            };
            (self.enter, self.end) = self.def.span(self.bl, self.loop_bars, 0.0, self.hold);
        }
        self.b = Some(b);
    }

    /// roll のループ長 (小節)。それ以外は 0
    fn roll_bars(&self) -> usize {
        if self.def.holds() { self.loop_bars } else { 0 }
    }

    /// テンポ (A の拍 / 分)
    fn tempo(&self) -> f64 {
        if self.overlaps {
            let p = (self.x / self.end).clamp(0.0, 1.0) as f32;
            self.t0 + (self.t1 - self.t0) * smooth(p) as f64
        } else if self.x < self.enter {
            self.t0
        } else {
            self.t1
        }
    }

    /// 繋ぎ方に渡す今の位置
    fn pos(&self) -> Pos {
        Pos {
            x: self.x,
            a0: self.a0,
            bl: self.bl,
            enter: self.enter,
            end: self.end,
            hold: self.hold,
            len: self.loop_bars,
            entered: self.b.is_some() && self.x >= self.enter,
        }
    }

    /// x での A の拍位置
    fn a_pos(&self) -> f64 {
        if self.moves {
            self.def.a_pos(&self.pos())
        } else {
            self.a0 + self.x
        }
    }

    /// x でのオートメーションの目標値
    fn automation(&self) -> Auto {
        let p = self.pos();
        let mut u = UNITY;
        u.g[1] = if p.entered { 1.0 } else { 0.0 };
        self.def.automation(&p, &mut u);
        u
    }

    /// 制御レート処理: 目標値の更新とフィルタ係数の反映
    fn control(&mut self) {
        self.target = self.automation();
        for d in 0..2 {
            if let Some(f) = &mut self.filt[d] {
                f.set("cutoff", self.target.cut[d]);
                f.control(&self.ctx);
            }
        }
        if let Some(f) = &mut self.fx {
            f.set("mix", self.target.wet);
            f.control(&self.ctx);
        }
    }

    fn tick(&mut self) -> (f32, f32) {
        if self.n.is_multiple_of(CTRL) {
            self.control();
        }
        self.n += 1;
        approach(&mut self.au, &self.target, SMOOTH);
        let au = self.au;
        let dx = self.tempo() / (60.0 * SR);

        // デッキ A
        let pa = self.a_pos();
        if pa < self.last_pa - 0.01 {
            // ループで巻き戻った: 飛ぶ前の続きから FADE 拍でクロスフェード
            self.xf = Some((self.last_pa + dx - pa, self.x));
        }
        self.last_pa = pa;
        self.fa = self.a.frame_at_beat(pa);
        // 伸縮していなければ今までどおり (ループの継ぎ目は下のクロスフェード)。伸縮中は伸縮器が飛びを継ぐ
        let plain = self.sa == 1.0 && self.st[0].is_locked();
        let (mut al, mut ar) = self.a.read_stretched(&mut self.st[0], self.fa, self.sa);
        if !plain {
            self.xf = None;
        }
        if let Some((off, x0)) = self.xf {
            let w = ((self.x - x0) / FADE) as f32;
            if w >= 1.0 {
                self.xf = None;
            } else {
                let (ol, or) = self.a.read(self.a.frame_at_beat(pa + off));
                al = al * w + ol * (1.0 - w);
                ar = ar * w + or * (1.0 - w);
            }
        }
        al *= au.g[0];
        ar *= au.g[0];
        al = self.iso[0].process(al, 0, au.iso[0]);
        ar = self.iso[0].process(ar, 1, au.iso[0]);
        if let Some(f) = &mut self.filt[0] {
            (al, ar) = fx1(f, al, ar, au.fw[0], &self.ctx);
        }
        if let Some(f) = &mut self.fx {
            let (dl, dr) = (al, ar);
            (al, ar) = fx1(f, al, ar, 1.0, &self.ctx);
            al = (al - dl * (1.0 - au.dry)) * au.post;
            ar = (ar - dr * (1.0 - au.dry)) * au.post;
        }

        // デッキ B
        let (mut bl, mut br) = (0.0, 0.0);
        if let Some(b) = self.b.clone()
            && self.x >= self.enter
        {
            self.fb = b.frame_at_beat(self.b0 + self.m * (self.x - self.enter)) + self.nudge;
            if !self.entered {
                // 入った瞬間に目標値を更新する。曲頭から入るなら (前は無音なので) フェードインせず頭のアタックを保つ
                self.entered = true;
                self.control();
                if self.fb < 1.0 {
                    self.au.g[1] = self.target.g[1];
                }
            }
            (bl, br) = b.read_stretched(&mut self.st[1], self.fb, self.sb);
            bl *= au.g[1];
            br *= au.g[1];
            bl = self.iso[1].process(bl, 0, au.iso[1]);
            br = self.iso[1].process(br, 1, au.iso[1]);
            if let Some(f) = &mut self.filt[1] {
                (bl, br) = fx1(f, bl, br, au.fw[1], &self.ctx);
            }
        }

        // 2 曲が重なる間はヘッドルームを取る (最終段にもリミッタがある)。
        // ロングミックスは帯域ごとにどちらか一方しか出ない時間が長いので、重なっている帯域の割合だけ取る
        let ov = if self.band_headroom {
            (0..3).map(|b| au.iso[0][b].min(au.iso[1][b])).sum::<f32>() / 3.0
        } else {
            1.0
        };
        let h = 1.0 - 0.3 * au.g[0].min(au.g[1]) * ov;
        self.x += dx;
        ((al + bl) * h, (ar + br) * h)
    }
}

/// トランジションの拍の配置: (開始小節頭の A の拍位置 a0, 1 小節の拍数, B が入る x, 終わる x)。
/// x は開始からの A の拍数。Roll は B が開始時に届いている場合の値
fn span(kind: TransitionKind, a: &Song, bar: usize, len: usize) -> (f64, f64, f64, f64) {
    let a0 = a.bar_beat(bar);
    let bl = match a.bar_beat(bar + 1) - a0 {
        d if bar < a.bars() && d > 0.0 => d,
        _ => 4.0,
    };
    let (enter, end) = kind.def().span(bl, len, a.bar_beat(bar + len) - a0, 0.0);
    (a0, bl, enter, end)
}

/// ループロールの段階 (ループ長 (小節), 回数)。L 小節 → L/2 → … → 1/16 小節とループの頭を保ったまま詰める。
/// 1 小節以上は 1 回ずつ、その先は 1 小節分 (1/2, 1/4, 1/8 ×1, 1/16 ×2)。合計は 2L 小節 (L=1: 2, 2: 4, 4: 8) で、
/// B はセットアップの最後の 2L 小節を無音で走らせた位置 (= 9 小節目の 2L 小節前) にいて、ロールの終わりに 9 小節目の頭が来る。
/// `waited` なら待ちのループで L 小節を聞かせ済みなので L/2 から
fn roll_phases(l: usize, waited: bool) -> Vec<(f64, f64)> {
    let mut v = vec![];
    let mut len = l as f64;
    while len >= 1.0 {
        v.push((len, 1.0));
        len /= 2.0;
    }
    v.extend([(0.5, 1.0), (0.25, 1.0), (0.125, 1.0), (0.0625, 2.0)]);
    if waited {
        v.remove(0);
    }
    v
}

/// A の CUE マーカー (曲のフレーム): OUT = トランジション開始、END = A が抜ける位置
/// (重なる種類は終了、エコー / リバーブは B が入る位置。位置が飛ぶスクラッチ / ロールとカットは無し)
fn out_cues(link: Link, a: &Song, a0: f64, enter: f64, end: f64) -> Vec<(f64, &'static str)> {
    let mut v = vec![(a.frame_at_beat(a0), "OUT")];
    let to = match link {
        Link::Overlap => end,
        Link::Tail => enter,
        Link::Clean => return v,
    };
    v.push((a.frame_at_beat(a0 + to), "END"));
    v
}

/// スクラッチの最後の回転 (逆に弾いたレコードが止まるまで) の長さ (A の拍)。
/// 16 分のこすりの山 (速度 0) から始まるように 1/32 拍単位で 1.1 拍に近い値
const SPIN: f64 = 1.125;
/// 最後の回転の弾いた瞬間の速さ (倍、負 = 逆回転)。ここから 0 まで落ちる
const SPIN_SPEED: f64 = -3.0;

/// スクラッチの動き。x = 掴んでからの A の拍、bl = 1 小節の拍数。戻り値は掴んだ位置からのずれ (拍)。
/// 小節の最後の [`SPIN`] 拍が最後の回転で、それより前はこすり ([`rub`]) をそのまま使う
fn scratch(x: f64, bl: f64) -> f64 {
    let rub = |x: f64| rub(x * 4.0 / bl) * bl / 4.0;
    let s = (bl - SPIN).max(0.0);
    if x < s {
        rub(x)
    } else {
        rub(s) + SPIN * spin((x - s) / SPIN)
    }
}

/// こすり (4/4 の 1 小節を u = 0〜4 拍で表す)。戻り値は掴んだ位置からのずれ (拍)
fn rub(u: f64) -> f64 {
    use std::f64::consts::TAU;
    if u < 2.0 {
        // 8 分ごとのベイビースクラッチ (前後に 1/4 拍、最大 1.6 倍速)
        0.25 * (1.0 - (TAU * u / 0.5).cos()) / 2.0
    } else {
        // 16 分で細かく
        0.125 * (1.0 - (TAU * u / 0.25).cos()) / 2.0
    }
}

/// 最後の回転の進み (p = 0〜1 は回転の中の割合、戻り値は SPIN 拍あたりの拍)。
/// 速さは SPIN_SPEED から 0 へ直線で落ちる (一定の摩擦で止まるターンテーブルの減速。音程も直線で下がる)
fn spin(p: f64) -> f64 {
    let p = p.clamp(0.0, 1.0);
    SPIN_SPEED * (p - p * p / 2.0)
}

// ---------------------------------------------------------------------------
// ミキサー
// ---------------------------------------------------------------------------

/// DJ ミキサー本体 (デッキ 2 本 + トランジション)
pub struct Dj {
    cur: Option<Arc<Song>>,
    /// cur の再生位置 (フレーム、等速再生)
    pos: f64,
    next: Option<Arc<Song>>,
    plan: Option<Plan>,
    tr: Option<Box<Transition>>,
    forced: Option<TransitionKind>,
    skip: bool,
    /// 次の曲が間に合わなかったら、この小節 (cur の 0 始まり) からループで延長する
    hold_bar: usize,
    rng: u64,
    last_kind: Option<TransitionKind>,
    /// 次の繋ぎの区分 (作曲前に [`next_link`](Self::next_link) で決める。None なら全種類から)
    class: Option<Link>,
    /// リミッタの前の帯域制限 (伸縮・スクラッチ・DJ のエフェクトの後の 20 Hz〜20 kHz)
    band: BandLimit,
    limiter: Limiter,
    out: u64,
    completed: u64,
    last: Option<TransitionRecord>,
    /// 検証用: トランジション中のデッキ B の読み出し位置をこのフレーム数ずらす (拍ずれの検出のテスト)
    pub nudge: f64,
    /// 検証用: roll のループ長 (小節) を固定する (取れない位置なら自動)
    pub loop_bars: Option<usize>,
    /// 波形をつかんで動かしている / 離して 1 倍速へ戻している途中 ([`Dj::grab`])
    scrub: Option<Scrub>,
    /// 再生テンポの倍率の決め方 (既定は [`TempoMode::Auto`])
    pub tempo: TempoMode,
    /// cur の伸縮の倍率 (音程を保ったテンポの倍率。cur の位置は 1 出力フレームにこれだけ進む)
    stretch: f64,
    /// cur の伸縮器
    st: Stretcher,
}

impl Dj {
    pub fn new(seed: u64) -> Dj {
        Dj {
            cur: None,
            pos: 0.0,
            next: None,
            plan: None,
            tr: None,
            forced: None,
            skip: false,
            hold_bar: 0,
            rng: seed ^ 0x9E37_79B9_7F4A_7C15,
            last_kind: None,
            class: None,
            band: BandLimit::new(SR as f32),
            limiter: Limiter::new(SR as f32),
            out: 0,
            completed: 0,
            last: None,
            nudge: 0.0,
            loop_bars: None,
            scrub: None,
            tempo: TempoMode::Auto,
            stretch: 1.0,
            st: Stretcher::new(),
        }
    }

    /// 曲を積む。最初の曲はすぐ再生され、以降は「次の曲」になる。
    /// 次の曲が既にあるときに呼ぶと置き換える ([`needs_next`](Self::needs_next) を見てから呼ぶ)
    pub fn push(&mut self, song: Arc<Song>) {
        if let Some(t) = &mut self.tr
            && t.b.is_none()
        {
            t.attach(song);
        } else if self.cur.is_none() && self.tr.is_none() {
            self.hold_bar = song.mix_out_bar();
            self.cur = Some(song);
            self.pos = 0.0;
            self.st = Stretcher::new();
        } else {
            self.next = Some(song);
            self.plan = None;
        }
    }

    /// 次の曲を欲しがっているか (再生中の曲と次の曲の 2 曲分だけ持つ)
    pub fn needs_next(&self) -> bool {
        match &self.tr {
            Some(t) => t.b.is_none(),
            None => self.cur.is_none() || self.next.is_none(),
        }
    }

    /// 次の曲が必要になるまでの秒数 (0 = 今すぐ必要)。全種類から選べるよう、最も早く始まる種類
    /// (ロングミックス) の開始位置までの時間を返す。それより遅れると選べる種類が減り、
    /// ミックスアウト位置を過ぎるとループで待つ
    pub fn secs_until_needed(&self) -> f64 {
        match (&self.tr, &self.cur) {
            (Some(t), _) if t.b.is_none() => 0.0,
            (Some(_), _) => f64::INFINITY,
            (None, Some(_)) if self.skip_waiting() => 0.0,
            (None, Some(a)) if self.next.is_none() => {
                let bar = self.hold_bar.min(a.earliest_mix_bar());
                ((a.meta.bars[bar] as f64 - self.pos) / SR / self.stretch).max(0.0)
            }
            (None, Some(_)) => f64::INFINITY,
            (None, None) => 0.0,
        }
    }

    /// 次の曲を作曲する前に呼ぶ: 今の曲から次の曲への繋ぎの区分 (拍を重ねる / 余韻が残る / 切る) を決める。
    /// 区分 → ジャンル → テンポの順に決める: 重ねるなら作曲は前の曲のテンポの近くを範囲に含むジャンル
    /// ([`crate::compose::next_genre`]) で、近いテンポ・近親調にし、重ねないならジャンル・テンポ・キーを大きく変えてよい
    /// ([`crate::compose::After`])。種類を固定していればその種類の区分、自動なら [`OVERLAP_SHARE`] /
    /// [`TAIL_SHARE`] の割合。決めた区分は [`choose`](Self::choose) が種類を選ぶときに使う (その区分の種類が
    /// 成立しなければ全種類から。重ねない前提で作った曲へは、重ねる種類に固定していても重ねない)
    pub fn next_link(&mut self) -> Link {
        let c = match (self.forced, &self.tr) {
            (Some(k), _) => k.link(),
            // B を待ってループで延長している (繋ぎはそのままロール)
            (None, Some(t)) if t.b.is_none() => Link::Clean,
            _ => match self.rand() {
                r if r < OVERLAP_SHARE => Link::Overlap,
                r if r < OVERLAP_SHARE + TAIL_SHARE => Link::Tail,
                _ => Link::Clean,
            },
        };
        self.class = Some(c);
        c
    }

    /// 次回以降のトランジションの種類を固定する (None で自動選択に戻す)
    pub fn set_transition(&mut self, kind: Option<TransitionKind>) {
        self.forced = kind;
        if self.tr.is_none() {
            self.plan = None;
        }
    }

    pub fn forced_transition(&self) -> Option<TransitionKind> {
        self.forced
    }

    /// 今すぐ (次の小節頭から) 次の曲へ繋ぐ。種類は通常と同じ規則で選ぶ (固定していればその種類)。
    /// 次の曲がまだ無ければ、今の曲をそのまま流して待ち、届いたら次の小節頭から繋ぐ
    /// (ミックスアウト位置まで届かなければ通常どおりループで待つ)。
    /// トランジション中と、既にスキップの予定があるとき、波形をつかんでいる間は無視する
    pub fn skip(&mut self) {
        if self.cur.is_none() || self.tr.is_some() || self.skip || self.scrub.is_some() {
            return;
        }
        self.skip = true;
        self.plan = None;
    }

    /// スキップを受け付けたが、次の曲のレンダリングを待っている
    pub fn skip_waiting(&self) -> bool {
        self.skip && self.tr.is_none() && self.next.is_none()
    }

    /// 再生位置を変える (トランジション中は無視)。検証やプレビュー用
    pub fn seek(&mut self, frame: f64) {
        if self.tr.is_none() {
            self.pos = frame.max(0.0);
            self.plan = None;
            self.st = Stretcher::new();
        }
    }

    /// 再生中の曲とその位置 (フレーム)。トランジション中は前の曲 (A)
    pub fn now_playing(&self) -> Option<(&Arc<Song>, f64)> {
        match &self.tr {
            Some(t) => Some((&t.a, t.fa)),
            None => self.cur.as_ref().map(|s| (s, self.pos)),
        }
    }

    /// 次の曲。トランジション中で既に鳴っていればその位置 (フレーム) も返す
    pub fn upcoming(&self) -> Option<(&Arc<Song>, Option<f64>)> {
        match &self.tr {
            Some(t) => t.b.as_ref().map(|b| (b, (t.x >= t.enter).then_some(t.fb))),
            None => self.next.as_ref().map(|s| (s, None)),
        }
    }

    pub fn transition_info(&self) -> Option<TransitionInfo> {
        if let Some(t) = &self.tr {
            return Some(TransitionInfo {
                kind: t.kind,
                active: true,
                waiting: t.b.is_none(),
                loop_bars: t.roll_bars(),
                progress: if t.b.is_none() {
                    0.0
                } else {
                    (t.x / t.end).clamp(0.0, 1.0) as f32
                },
                starts_in: 0.0,
                wanted: t.wanted,
                skip: t.skip,
            });
        }
        self.plan.map(|p| TransitionInfo {
            kind: p.kind,
            active: false,
            waiting: false,
            loop_bars: if p.kind.def().holds() { p.len } else { 0 },
            progress: 0.0,
            starts_in: ((p.at - self.pos) / SR / self.stretch).max(0.0),
            wanted: p.wanted,
            skip: p.skip,
        })
    }

    /// 波形表示用のデッキ A (再生中) / B (次の曲) の状態。
    /// B の位置は「予定どおりに進めば B が入る瞬間にミックスイン点に来る」実時間の位置関係で返す
    pub fn view(&self) -> [Option<DeckView>; 2] {
        let deck_b = |b: &Arc<Song>, b0: f64, beat: f64, tempo: f64, m: f64| {
            let frame = b.frame_at_beat(beat);
            DeckView {
                wave: b.wave.clone(),
                frame,
                speed: m * tempo / b.meta.bpm_at(frame.max(0.0) as u64),
                jumpy: false,
                cues: vec![(b.frame_at_beat(b0), "IN")],
            }
        };
        if let Some(t) = &self.tr {
            let tempo = t.tempo();
            let a = DeckView {
                wave: t.a.wave.clone(),
                frame: t.fa,
                speed: tempo / t.a.meta.bpm_at(t.fa.max(0.0) as u64),
                jumpy: t.moves,
                cues: out_cues(link_of(t.def.link()), &t.a, t.a0, t.enter, t.end),
            };
            let b =
                t.b.as_ref()
                    .map(|b| deck_b(b, t.b0, t.b0 + t.m * (t.x - t.enter), tempo, t.m));
            return [Some(a), b];
        }
        let Some(a) = &self.cur else {
            return [None, None];
        };
        let mut da = DeckView {
            wave: a.wave.clone(),
            frame: self.pos,
            speed: if self.scrub.is_some() {
                1.0
            } else {
                self.stretch
            },
            jumpy: self.scrub.is_some(),
            cues: vec![],
        };
        let db = match (&self.next, self.plan) {
            (Some(b), Some(p)) => {
                let (a0, _, enter, end) = span(p.kind, a, p.bar, p.len);
                da.cues = out_cues(p.kind.link(), a, a0, enter, end);
                let b0 = b.bar_beat(b.entry_bar(p.kind));
                let x = a.beat_at_frame(self.pos) - a0;
                let tempo = a.meta.bpm_at(self.pos as u64) * self.stretch;
                Some(deck_b(b, b0, b0 + p.m * (x - enter), tempo, p.m))
            }
            _ => None,
        };
        [Some(da), db]
    }

    /// 完了したトランジションの数
    pub fn completed(&self) -> u64 {
        self.completed
    }

    pub fn last_transition(&self) -> Option<TransitionRecord> {
        self.last
    }

    /// 出力したフレーム数
    pub fn frames_out(&self) -> u64 {
        self.out
    }

    /// `out` (インターリーブ L/R) を埋める。曲が無い間は無音
    pub fn process(&mut self, out: &mut [f32]) {
        // エコー / リバーブ / フィルタの帰還が無音で非正規化数に張り付くと x86 で遅くなる
        let _ftz = crate::render::FtzGuard::new();
        for fr in out.as_chunks_mut::<2>().0 {
            let (mut l, mut r) = self.tick();
            self.band.process(&mut l, &mut r);
            self.limiter.process(&mut l, &mut r, CEILING);
            fr[0] = l;
            fr[1] = r;
            self.out += 1;
        }
    }

    fn tick(&mut self) -> (f32, f32) {
        if self.tr.is_none() {
            let Some(a) = self.cur.clone() else {
                return (0.0, 0.0);
            };
            if self.plan.is_none()
                && let Some(b) = self.next.clone()
            {
                self.plan = Some(self.choose(&a, &b));
            }
            if self.scrub.is_some() {
                return self.scrub_tick(&a);
            }
            if let Some(p) = self.plan
                && self.pos >= p.at
            {
                let b = self.next.take();
                self.begin(p.kind, a, p.bar, p.len, p.m, b);
                let t = self.tr.as_mut().unwrap();
                t.wanted = p.wanted;
            } else if self.pos >= a.meta.bars[self.hold_bar] as f64 {
                // 次の曲が間に合わない: ミックスアウト位置から 4 小節 (フレーズ境界で取れなければ 2、1 小節) をループして待つ
                let b = self.next.take();
                let s = self.hold_bar;
                let l = [4, 2, 1]
                    .into_iter()
                    .find(|&l| s.is_multiple_of(l) && s + l <= a.bars())
                    .unwrap_or(1);
                self.begin(TransitionKind::Roll, a, s, l, 1.0, b);
            } else {
                self.stretch_step(&a);
                let s = a.read_stretched(&mut self.st, self.pos, self.stretch);
                self.pos += self.stretch;
                return s;
            }
        }
        let t = self.tr.as_mut().unwrap();
        let s = t.tick();
        if t.enter_out.is_none() && t.b.is_some() && t.x >= t.enter {
            t.enter_out = Some(self.out);
        }
        if t.x >= t.end {
            self.finish();
        }
        s
    }

    fn begin(
        &mut self,
        kind: TransitionKind,
        a: Arc<Song>,
        bar: usize,
        len: usize,
        m: f64,
        b: Option<Arc<Song>>,
    ) {
        let mut t = Transition::new(kind, a, bar, len, m, b, self.pos, self);
        t.st[0] = std::mem::take(&mut self.st);
        self.tr = Some(Box::new(t));
        self.class = None;
        self.cur = None;
        self.plan = None;
    }

    fn finish(&mut self) {
        let t = self.tr.take().unwrap();
        let b = t.b.clone().unwrap();
        self.pos = b.frame_at_beat(t.b0 + t.m * (t.x - t.enter));
        self.hold_bar = b.mix_out_bar();
        self.last = Some(TransitionRecord {
            kind: t.kind,
            start: t.start_out,
            enter: t.enter_out.unwrap_or(self.out),
            end: self.out,
            bpm: (t.t0, t.t1 * t.m),
            waited: t.waited,
            loop_bars: t.roll_bars(),
            skip: t.skip,
            wanted: t.wanted,
            stretch: (t.sa, t.sb),
        });
        // B は入った時の倍率のまま続け、stretch_step が 1 小節あたり DRIFT_PER_BAR で元のテンポへ戻す
        // (戻り切る前に次の曲が決まれば、今の倍率からそのまま次の寄せに入る)
        let mut t = t;
        self.st = std::mem::take(&mut t.st[1]);
        self.stretch = t.sb;
        self.cur = Some(b);
        self.skip = false;
        self.last_kind = Some(t.kind);
        self.completed += 1;
    }

    /// 通常再生の 1 フレームごとに、cur の伸縮の倍率を目標へ近づける。
    /// 次の曲が決まっていれば歩み寄りの倍率 ([`Plan::drift`]) へ [`DRIFT_PER_BAR`] でゆっくり寄せ、寄せ切れていなければ
    /// 開始の [`RAMP_BARS`] 小節前から [`RAMP_PER_BAR`] で速く寄せる。次の曲が無ければ (繋ぎの後の B) ゆっくり 1 へ戻す
    fn stretch_step(&mut self, a: &Song) {
        let (target, per_bar) = match self.tempo {
            TempoMode::Off => (1.0, f64::INFINITY),
            TempoMode::Fixed(r) => (clamp_stretch(r), f64::INFINITY),
            TempoMode::Auto => match self.plan {
                Some(p) if self.pos >= a.meta.bars[p.bar.saturating_sub(RAMP_BARS)] as f64 => {
                    (p.drift, RAMP_PER_BAR)
                }
                Some(p) => (p.drift, DRIFT_PER_BAR),
                None => (1.0, DRIFT_PER_BAR),
            },
        };
        if self.stretch != target {
            let bar = 4.0 * 60.0 * SR / a.meta.bpm_at(self.pos.max(0.0) as u64);
            self.stretch = toward(self.stretch, target, per_bar * self.stretch / bar);
        }
    }

    /// 再生速度の倍率 (曲のフレーム / 出力フレーム): [再生中の曲 (トランジション中は A), 鳴っている B]。
    /// 通常再生は伸縮の倍率、トランジション中は拍クロックのテンポから (重ねる種類の可変速を含む)
    pub fn speeds(&self) -> [f64; 2] {
        match &self.tr {
            Some(t) => {
                let tempo = t.tempo();
                let a = tempo / t.a.meta.bpm_at(t.fa.max(0.0) as u64);
                let b =
                    t.b.as_ref()
                        .filter(|_| t.x >= t.enter)
                        .map_or(1.0, |b| t.m * tempo / b.meta.bpm_at(t.fb.max(0.0) as u64));
                [a, b]
            }
            None => [self.stretch, 1.0],
        }
    }

    /// 現在位置より後の最初の小節頭 (0 始まり、1 以上)
    fn next_bar(&self, a: &Song) -> usize {
        a.meta
            .bars
            .partition_point(|&f| (f as f64) < self.pos + 1.0)
            .clamp(1, a.bars())
    }

    fn rand(&mut self) -> f64 {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        (self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// 次のトランジションの種類と位置を決める
    fn choose(&mut self, a: &Song, b: &Song) -> Plan {
        use TransitionKind as K;
        let nb = a.bars();
        let kb = self.next_bar(a);
        let kout = a.mix_out_bar();
        let bi = b.mix_in_bar();
        let ta = a.meta.bpm_at(a.meta.bars[kout]);
        let tb = b.meta.bpm_at(b.meta.bars[bi]);
        // 倍 / 半テンポ関係も含めて一番近い拍の対応を取る
        let m = tempo_relation(ta, tb);
        // A は今から歩み寄りの倍率 (B のテンポとの差の MEET_RATIO) へゆっくり寄せる (伸縮、音程は変わらない)。
        // bar の頭に来たときの A の倍率の見込み
        let drift = a_share(tb / m / ta);
        let (mode, pos, s_now) = (self.tempo, self.pos, self.stretch);
        let s_at = move |bar: usize| match mode {
            TempoMode::Auto => {
                let bars = (a.meta.bars[bar] as f64 - pos).max(0.0) / (4.0 * 60.0 * SR / ta);
                toward(s_now, drift, DRIFT_PER_BAR * bars)
            }
            _ => s_now,
        };
        // 繋ぎの開始 (bar の頭) での A と B の伸縮の倍率の見込み。伸縮するときは、A は開始の RAMP_BARS 小節前
        // から速く寄せ (stretch_step)、B は A のテンポへ ±5% の範囲で寄せて入る (Transition::attach)。伸縮しないときは
        // A は今の倍率のまま、B は 1
        let meet = |bar: usize| match mode {
            TempoMode::Auto => {
                let at = a.meta.bars[bar] as f64;
                let from =
                    (a.meta.bars[bar.saturating_sub(RAMP_BARS)] as f64).clamp(pos, at.max(pos));
                let bar_len = 4.0 * 60.0 * SR / ta;
                let s0 = toward(s_now, drift, DRIFT_PER_BAR * (from - pos) / bar_len);
                let sa = toward(s0, drift, RAMP_PER_BAR * (at - from).max(0.0) / bar_len);
                (sa, clamp_stretch(m * ta * sa / tb))
            }
            _ => (s_at(bar), 1.0),
        };
        // テンポ差が大きいか (エコーの重み・固定した種類の代わりの選び方に使う。A・B を寄せた後の実テンポで比べる)
        let tempo_ok = {
            let (sa, sb) = meet(kout);
            (tb * sb / m / (ta * sa) - 1.0).abs() <= MAX_TEMPO_DIFF
        };
        // 重ねてよいか: 伸縮するときは、両方を伸縮で寄せた後に残る差が OVERLAP_TOLERANCE_BPM 以内。伸縮しないときは
        // 今までどおり差 MAX_TEMPO_DIFF まで。どちらも重ねる間の残りの差は可変速で寄せる
        let overlap_ok_at = |bar: usize| {
            let (sa, sb) = meet(bar);
            match mode {
                TempoMode::Auto => (tb * sb / m - ta * sa).abs() <= OVERLAP_TOLERANCE_BPM,
                _ => (tb / m / (ta * sa) - 1.0).abs() <= MAX_TEMPO_DIFF,
            }
        };
        // 重ねる間は両方が同じテンポで鳴るので、B は A に対して 12·log2(m·ta'/tb') 半音ずれる (ta'・tb' は伸縮で
        // 寄せた後の A・B のテンポ。残りの差は可変速なので音程差になる)。そのずれを含めて同じキー (相対調含む) か
        // 5 度関係で、半音に丸めた残りが小さければ長く重ねても濁りにくい
        let (sa, sb) = meet(kout);
        let shift = 12.0 * (m * ta * sa / (tb * sb)).log2();
        let cents = 100.0 * (shift - shift.round());
        let key_ok = cents.abs() <= 20.0
            && matches!(
                (b.key_class(b.meta.bars[bi]) - a.key_class(a.meta.bars[kout])
                    + shift.round() as i32)
                    .rem_euclid(12),
                0 | 5 | 7
            );
        let b_beats = b.beat_at_frame(b.meta.total_frames as f64);
        let skip = self.skip;
        // 以前は roll のループ長 (1 / 2 / 4、スキップは 1 / 2) を乱数で選んでいた。種類の自動選択の並びを変えないよう、乱数は同じ回数だけ進める
        for &n in if skip { &[1, 2][..] } else { &[1, 2, 4] } {
            if Some(n) != self.loop_bars {
                self.rand();
            }
        }
        let ahead = |bar: usize| a.meta.bars[bar] as f64 >= self.pos;
        let q = Bars {
            bars: nb,
            mix_out: kout,
            skip,
            forced: self.forced.is_some(),
            b_intro: b.mix_in_len(),
            b_setup: b.entry_bar_by(Link::Clean) - bi,
            loop_bars: self.loop_bars,
        };
        let fit = Fit {
            double_time: m != 1.0,
            key_ok,
            tempo_ok,
            cents,
        };
        let start = |k: K| -> Option<(usize, usize)> {
            let d = k.def();
            let overlap = d.link() == sdk::Link::Overlap;
            d.lens(&q).into_iter().find_map(|n| {
                // スキップはどの種類も次の小節頭から (ビートマッチは小節頭から合う)
                let mut s = if skip { kb } else { d.start(&q, n) };
                if !ahead(s) {
                    // 予定位置を過ぎていたら次のフレーズ (重なる種類) か次の小節から
                    s = if overlap { kb.div_ceil(8) * 8 } else { kb };
                }
                // 重ねる種類は、テンポを寄せられて、B の曲が重ねる長さより長いこと
                let ok = if overlap {
                    overlap_ok_at(s)
                        && d.fits(&q, s, n)
                        && b.bar_beat(bi) + m * (a.bar_beat(s + n) - a.bar_beat(s)) <= b_beats
                } else {
                    d.fits(&q, s, n)
                };
                ok.then_some((s, n))
            })
        };
        let cands: Vec<(K, usize, usize)> = K::ALL
            .into_iter()
            .filter_map(|k| start(k).map(|(s, n)| (k, s, n)))
            .collect();
        // 指定された種類が成立しなければ近い種類へ (例: テンポ差が大きいロングミックス → リバーブアウト)
        // 次の曲が重ねない前提 (テンポ・キーが離れている) で作られていれば、重ねる種類に固定していても重ねない
        // (固定は次の次の曲から効く。表示は「… の代わり」)
        let no_overlap = self.class.is_some_and(|c| c != Link::Overlap);
        let forced = self.forced.and_then(|f| {
            let mut k = f;
            // 代わりの種類を辿る (cut で終わる。辿り方が輪になっていても種類の数で止める)
            for _ in 0..=K::ALL.len() {
                if let Some(&c) = cands
                    .iter()
                    .find(|c| c.0 == k && !(no_overlap && k.overlaps()))
                {
                    return Some(c);
                }
                if k == K::Cut {
                    return None;
                }
                k = K::from_name(k.def().fallback(&fit))?;
            }
            None
        });
        let pick = match forced {
            Some(c) => Some(c),
            None => {
                // 自動選択は自動選択の候補に入る種類だけから
                let cands = cands.into_iter().filter(|x| x.0.def().auto());
                // 作曲前に決めた区分 (重ねる / 重ねない) の種類だけから。成立する種類が無ければ全種類から
                // (種類を固定しているときは区分より固定を優先する)
                let cands: Vec<_> = match self.class {
                    Some(c) if cands.clone().any(|x| x.0.link() == c) => {
                        cands.filter(|x| x.0.link() == c).collect()
                    }
                    _ => cands.collect(),
                };
                // 重みは種類が相性 (倍テンポ・キー・テンポ差・音程のずれ) から決める
                let mut w: Vec<f64> = cands
                    .iter()
                    .map(|&(k, _, _)| k.def().weight(&fit))
                    .collect();
                // 同じ種類は続けない (他に候補がある限り)
                let other = cands
                    .iter()
                    .zip(&w)
                    .any(|(c, &w)| Some(c.0) != self.last_kind && w > 0.0);
                for (c, w) in cands.iter().zip(&mut w) {
                    if other && Some(c.0) == self.last_kind {
                        *w = 0.0;
                    }
                }
                let mut r = self.rand() * w.iter().sum::<f64>();
                cands
                    .iter()
                    .zip(&w)
                    .find(|&(_, &w)| {
                        r -= w;
                        w > 0.0 && r < 0.0
                    })
                    .map(|(c, _)| *c)
            }
        };
        let (kind, bar, len) = pick.unwrap_or((K::Cut, kb, 0));
        Plan {
            drift,
            kind,
            bar,
            at: a.meta.bars[bar] as f64,
            len,
            m: if kind.overlaps() { m } else { 1.0 },
            wanted: self.forced.filter(|&f| f != kind),
            skip,
        }
    }
}

// ---------------------------------------------------------------------------
// 波形をつかんで動かす (スクラッチ風のシーク)
// ---------------------------------------------------------------------------

// 触り心地の調整用 (実機で手の動きに合わせて決める)。ポインタは UI の更新周期 (約 30 Hz) でしか届かないので、
// 位置は飛ばさず「目標を均す → 目標との差から速度を決める → 速度を均す」の 3 段で追う (段付き・クリックを出さない)

/// 目標 (ポインタの位置) を均す時定数 (秒)。目標は約 33 ms ごとに段々に動くので、この程度で均さないと
/// 速度が 30 Hz で揺れてピッチがうなる。長いほど滑らかだが手から遅れる
const SCRUB_AIM: f64 = 0.03;
/// 均した目標との差を何秒で詰める速さで追うか。短いほど手に吸い付くが、ポインタの段々が音に出やすい
const SCRUB_FOLLOW: f64 = 0.02;
/// 速度 (= ピッチ) を均す時定数 (秒)。速度の段差を丸める。SCRUB_FOLLOW の 1/4 以下なら行き過ぎない
const SCRUB_INERTIA: f64 = 0.004;
/// 離した後に 1 倍速へ戻る時定数 (秒)。ターンテーブルの立ち上がりのように短く
const SCRUB_RELEASE: f64 = 0.03;
/// 速度の上限 (倍)。ポインタを速く振りすぎたときに、補間読み出しの折り返し雑音が耳障りになるのと、
/// 一瞬で何秒も飛んでつかんだ感じが無くなるのを抑える (スクラッチの繋ぎは最大 3 倍)
const SCRUB_MAX_SPEED: f64 = 4.0;
/// 離したときに目標位置との差がこの秒数を超えていれば、目標位置へ飛ぶ ([`Dj::release`])
const SCRUB_SNAP: f64 = 0.002;
/// この速さ (倍) 未満は音量を絞る。止めていれば無音 (止まった位置のサンプル値が直流で残らない)
const SCRUB_GATE: f64 = 0.1;
/// つかんで動かせる範囲の終わり: 次の繋ぎ (またはループでの延長) の開始のこの秒数手前
pub const SCRUB_MARGIN: f64 = 0.5;

/// つかんでいる状態。位置そのものは [`Dj::pos`] で、速度 `vel` (倍) で進める
struct Scrub {
    /// ポインタが指す位置 (曲のフレーム) と、それを均したもの
    target: f64,
    aim: f64,
    /// つかんでいる (false = 離して 1 倍速へ戻している)
    held: bool,
    vel: f64,
    gain: f32,
    /// 離した瞬間に目標位置へ飛んだときの、元の位置の読み出し (位置, 速度, クロスフェードの進み 0〜1)。
    /// [`SCRUB_RELEASE`] 秒でこちらを消し、目標位置の音を出す
    jump: Option<(f64, f64, f64)>,
}

/// 時定数 (秒) → 1 サンプルあたりの一次遅れの係数
fn per_sample(secs: f64) -> f64 {
    1.0 / (secs * SR)
}

impl Dj {
    /// 再生中の曲の波形をつかむ: 通常再生を止め、以後は [`scrub_by`](Self::scrub_by) で動かした位置へ
    /// 可変速で追従する (逆方向なら逆再生、止めれば無音)。新しくつかんだときは `back` フレーム巻き戻した位置から
    /// (出力のバッファに先行して書いた分を捨てて、聞こえている位置に合わせるため) で、そのとき true を返す。
    /// 離して戻している途中なら、巻き戻さずにつかみ直す (false)。
    /// トランジション中・スキップの予定があるときは何もしない (false)
    pub fn grab(&mut self, back: f64) -> bool {
        if self.tr.is_some() || self.cur.is_none() || self.skip {
            return false;
        }
        let fresh = self.scrub.is_none();
        if fresh {
            // 伸縮中は実際に読んでいる位置 (公称位置からずれている) からつかむ (音が途切れないように)。
            // つかんでいる間は可変速の読み出しで、離した後は今の位置から伸縮し直す
            self.pos = (self.pos + self.st.deviation() - back).max(0.0);
            self.st = Stretcher::new();
        }
        let s = self.scrub.get_or_insert(Scrub {
            target: 0.0,
            aim: 0.0,
            held: true,
            vel: 1.0,
            gain: 1.0,
            jump: None,
        });
        (s.target, s.aim, s.held) = (self.pos, self.pos, true);
        fresh
    }

    /// つかんだ位置を `frames` (曲のフレーム、負 = 巻き戻し) だけ動かす。曲頭〜[`scrub_limit`](Self::scrub_limit) に収める
    pub fn scrub_by(&mut self, frames: f64) {
        let lim = self.scrub_limit();
        if let Some(s) = &mut self.scrub
            && s.held
        {
            s.target = (s.target + frames).min(lim).max(0.0);
        }
    }

    /// 離す: 離した瞬間の目標位置 (ポインタが指す位置) から通常再生へ。追従が追いついていなければ
    /// (すぐ離した、速く動かしていた) 目標位置へ [`SCRUB_RELEASE`] 秒のクロスフェードで飛んで 1 倍速で続ける。
    /// 追いついていれば (止めてから離した) その位置から短い時間で 1 倍速に戻す
    pub fn release(&mut self) {
        let lim = self.scrub_limit();
        if let Some(s) = &mut self.scrub
            && s.held
        {
            s.held = false;
            let to = s.target.min(lim).max(0.0);
            if (to - self.pos).abs() > SCRUB_SNAP * SR {
                s.jump = Some((self.pos, s.vel, 0.0));
                (self.pos, s.vel) = (to, 1.0);
            }
        }
    }

    /// `frame` (曲のフレーム) へ一気に飛ぶ: つかんで ([`grab`](Self::grab)) 目標を置いてすぐ離す
    /// ([`release`](Self::release)) ので、離したときと同じ [`SCRUB_RELEASE`] 秒のクロスフェードで飛ぶ。
    /// 位置は曲頭〜[`scrub_limit`](Self::scrub_limit) に収める。断る条件も grab と同じ (トランジション中・
    /// スキップの予定があるときは何もしない)。戻り値は grab と同じ (新しくつかんで `back` 巻き戻したら true)
    pub fn seek_to(&mut self, frame: f64, back: f64) -> bool {
        let fresh = self.grab(back);
        let lim = self.scrub_limit();
        if let Some(s) = &mut self.scrub {
            s.target = frame.min(lim).max(0.0);
            self.release();
        }
        fresh
    }

    /// つかんでいる、または離して 1 倍速へ戻している途中
    pub fn scrubbing(&self) -> bool {
        self.scrub.is_some()
    }

    /// つかんで動かせる位置の上限 (曲のフレーム): 次の繋ぎの開始 (予定が無ければループで延長する位置) の
    /// [`SCRUB_MARGIN`] 秒手前。そこから先は離した後に通常どおり繋ぐ
    pub fn scrub_limit(&self) -> f64 {
        let Some(a) = &self.cur else {
            return 0.0;
        };
        let hold = a.meta.bars[self.hold_bar] as f64;
        let at = self.plan.map_or(hold, |p| p.at.min(hold));
        (at - SCRUB_MARGIN * SR).max(0.0)
    }

    /// つかんでいる間の 1 サンプル。読み出しはスクラッチの繋ぎと同じ補間付きの可変速 ([`Song::read`])
    fn scrub_tick(&mut self, a: &Song) -> (f32, f32) {
        let lim = self.scrub_limit();
        let s = self.scrub.as_mut().unwrap();
        let (want, k) = if s.held {
            s.aim += (s.target - s.aim) * per_sample(SCRUB_AIM);
            let v = (s.aim - self.pos) / (SCRUB_FOLLOW * SR);
            (v.clamp(-SCRUB_MAX_SPEED, SCRUB_MAX_SPEED), SCRUB_INERTIA)
        } else {
            (1.0, SCRUB_RELEASE)
        };
        s.vel += (want - s.vel) * per_sample(k);
        if s.held {
            // 繋ぎの開始の手前で止める (繋ぎの予定が変わって上限が手前に来たときも先へは進めない)
            s.vel = s.vel.min((lim - self.pos).max(0.0));
        }
        let gate = (s.vel.abs() / SCRUB_GATE).min(1.0) as f32;
        s.gain += (gate - s.gain) * 0.01; // 約 2 ms
        let (mut l, mut r) = a.read(self.pos);
        if let Some((p, v, t)) = &mut s.jump {
            // 離す前の位置の音を消しながら、飛んだ先の音を出す
            *t += per_sample(SCRUB_RELEASE);
            let w = t.min(1.0) as f32;
            let (ol, or) = a.read(*p);
            (l, r) = (ol + (l - ol) * w, or + (r - or) * w);
            *p += *v;
            if *t >= 1.0 {
                s.jump = None;
            }
        }
        let g = s.gain;
        self.pos += s.vel;
        if self.pos < 0.0 {
            (self.pos, s.vel) = (0.0, 0.0);
        }
        if !s.held && (s.vel - 1.0).abs() < 1e-4 && s.gain > 0.999 && s.jump.is_none() {
            self.scrub = None;
        }
        (l * g, r * g)
    }
}

// ---------------------------------------------------------------------------
// 検証
// ---------------------------------------------------------------------------

/// 検証用の PCM 統計
#[derive(Debug, Clone, Copy)]
pub struct PcmStats {
    pub peak: f32,
    /// NaN / Inf の数
    pub non_finite: usize,
    /// 10 ms 窓の RMS が -50 dBFS 未満の区間の最長 (秒)
    pub longest_quiet: f64,
    /// クリック指標: サンプル間の段差 ÷ 周囲 ±32 サンプルの平均段差、の最大 (段差 0.05 以上の点だけ見る)
    pub click: f32,
}

pub fn pcm_stats(pcm: &[f32]) -> PcmStats {
    let peak = pcm
        .iter()
        .filter(|x| x.is_finite())
        .fold(0f32, |m, x| m.max(x.abs()));
    let non_finite = pcm.iter().filter(|x| !x.is_finite()).count();
    let (mut run, mut longest) = (0usize, 0usize);
    for w in pcm.chunks(960) {
        let rms = (w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32).sqrt();
        run = if rms < 0.00316 { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let mut click = 0f32;
    for ch in 0..2 {
        let d: Vec<f32> = pcm
            .iter()
            .skip(ch)
            .step_by(2)
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .collect();
        const W: usize = 32;
        for i in W..d.len().saturating_sub(W) {
            if d[i] < 0.05 {
                continue;
            }
            let around = (d[i - W..i].iter().sum::<f32>() + d[i + 1..=i + W].iter().sum::<f32>())
                / (2 * W) as f32;
            click = click.max(d[i] / (around + 1e-3));
        }
    }
    PcmStats {
        peak,
        non_finite,
        longest_quiet: longest as f64 * 0.01,
        click,
    }
}

/// 拍位置の検証結果
#[derive(Debug, Clone, Copy)]
pub struct Alignment {
    pub kind: TransitionKind,
    /// 比べた B のキックの数
    pub checked: usize,
    /// 拍位置のずれの最大 (ms)
    pub max_offset_ms: f64,
}

/// トランジションで B のキックが A の拍のグリッドに乗っているかを、譜面のキック位置とデッキの読み出し位置から
/// 直接調べる (音は描画しない。音からのアタック検出は、フェード中の小さいキックや余韻の長いキックで外れるのでやめた)。
///
/// B のキックが鳴る出力フレーム (デッキ B の読み出し位置がキックのフレームを過ぎた瞬間) での A の拍位置と、
/// そのキックの B の拍位置 (A の拍に換算) の差を 1 拍で割った余りをずれとする。付点 8 分や 3-3-2 の裏のキックも
/// 自分の拍位置ごと比べるので、グリッドが揃っていればずれは 0。16 分のグリッドに乗らないキック (3 連など) は数えない。
/// A の拍位置は、重なる種類はデッキ A の読み出し位置、それ以外は開始直前の位置から A のテンポで延ばしたもの
/// (スクラッチ・ロールで A が飛んでも元の拍で比べる)。重なる種類はトランジション中の全ての B のキックで比べる。
/// それ以外は B が入った瞬間の B の拍位置で比べ (入った後の B は本来のテンポで鳴るので、A の拍と比べられるのはこの瞬間だけ)、ms は B のテンポで換算する (`loop_bars` は roll のループ長の固定)。
/// `tempo` が [`TempoMode::Off`] 以外なら、伸縮して A の曲頭から回す (`mix` と同じ)
pub fn verify_alignment(
    a: &Score,
    b: &Score,
    kind: TransitionKind,
    loop_bars: Option<usize>,
    tempo: TempoMode,
) -> Result<Alignment, String> {
    let song = |s: &Score| -> Result<Arc<Song>, String> {
        let meta = crate::render::Renderer::new(s)?.meta().clone();
        Ok(Arc::new(Song::new(s.title.clone(), s.genre, meta, vec![])))
    };
    measure_alignment(
        song(a)?,
        song(b)?,
        &crate::compose::kick_beats(b),
        kind,
        loop_bars,
        0.0,
        &|dj| {
            dj.tempo = tempo;
            // 伸縮するなら `mix` と同じく曲頭から (次の曲へ寄せた後の実テンポで種類が決まるため)
            if tempo != TempoMode::Off {
                dj.seek(0.0);
            }
        },
    )
}

/// [`verify_alignment`] の本体。`kicks` は B のキックの拍位置、`nudge` はデッキ B の読み出しをわざとずらすフレーム数、
/// `prep` は 2 曲を積んだ後、トランジションまでの間に Dj に対して行う操作 (つかんで動かすなど)
fn measure_alignment(
    sa: Arc<Song>,
    sb: Arc<Song>,
    kicks: &[f64],
    kind: TransitionKind,
    loop_bars: Option<usize>,
    nudge: f64,
    prep: &dyn Fn(&mut Dj),
) -> Result<Alignment, String> {
    let mut dj = Dj::new(1);
    dj.nudge = nudge;
    dj.loop_bars = loop_bars;
    dj.set_transition(Some(kind));
    dj.push(sa.clone());
    dj.seek(sa.meta.bars[sa.mix_out_bar().saturating_sub(10)] as f64);
    dj.push(sb.clone());
    prep(&mut dj);
    // (フレーム, 拍)。16 分のグリッドに乗るものだけ
    let kicks: Vec<(f64, f64)> = kicks
        .iter()
        .filter(|&&k| (k * 4.0 - (k * 4.0).round()).abs() < 1e-6)
        .map(|&k| (sb.frame_at_beat(k), k))
        .collect();
    let mut buf = [0f32; 2];
    // トランジション開始直前の (出力フレーム, A の拍位置, A のテンポ)
    let mut anchor = (0u64, 0.0, 120.0);
    // 前の出力フレームの (A の拍位置, デッキ B の読み出し位置)
    let mut prev: Option<(f64, f64)> = None;
    let (mut worst, mut checked) = (0f64, 0usize);
    let limit = dj.out + 600 * SAMPLE_RATE as u64;
    while dj.out < limit {
        dj.process(&mut buf);
        let o = dj.out - 1;
        let t = match (&dj.tr, dj.completed()) {
            (Some(t), _) => t,
            (None, 0) => {
                let f = dj.pos - dj.stretch;
                anchor = (
                    o,
                    sa.beat_at_frame(f),
                    sa.meta.bpm_at(f.max(0.0) as u64) * dj.stretch,
                );
                continue;
            }
            _ => break,
        };
        if !t.entered {
            continue;
        }
        let fb = t.fb;
        if !kind.overlaps() {
            // B が入った瞬間の B の拍位置と、開始直前から A のテンポで延ばした A の拍位置を比べる
            let xa = anchor.1 + (o - anchor.0) as f64 * anchor.2 / (60.0 * SR);
            let d = xa - sb.beat_at_frame(fb) / t.m;
            // ms は B のテンポで (入った後の B は本来の速さで鳴る)
            worst = (d - d.round()).abs() * 60.0 / t.tempo() * 1000.0;
            checked = 1;
            break;
        }
        // この出力フレームで鳴った B のキック。A の拍位置 (デッキ A の読み出し位置) をキックの瞬間に補間する。
        // 入った瞬間のフレームのキックも含める (前のフレームは 1 フレーム前とみなす)
        let xa = sa.beat_at_frame(t.fa);
        let (xp, fp) = prev.unwrap_or((xa - t.tempo() / (60.0 * SR), fb - 1.0));
        prev = Some((xa, fb));
        let mut i = kicks.partition_point(|k| k.0 <= fp);
        while i < kicks.len() && kicks[i].0 <= fb {
            let (kf, kb) = kicks[i];
            let xk = xa - (fb - kf) / (fb - fp) * (xa - xp);
            let d = xk - kb / t.m;
            // 1 拍のフレーム数は A の拍位置の進み方から (重なる種類はテンポが動く)
            worst = worst.max((d - d.round()).abs() / (xa - xp) / SR * 1000.0);
            checked += 1;
            i += 1;
        }
    }
    if dj.last_transition().is_some_and(|r| r.kind != kind)
        || dj.tr.as_ref().is_some_and(|t| t.kind != kind)
    {
        return Err(format!("{kind} を指定したが別の種類になった"));
    }
    if checked == 0 {
        return Err("比べる B のキックが無い".into());
    }
    Ok(Alignment {
        kind,
        checked,
        max_offset_ms: worst,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::Genre;
    use crate::render::{KeyMark, SectionMark, TempoMark};
    use std::sync::OnceLock;

    const NEON: &str = include_str!("../../../tests/fixtures/neon_highway.yaml");
    const SUNSET: &str = include_str!("../../../tests/fixtures/sunset_drive.yaml");

    /// テンポだけのダミー曲 (PCM 無し、計画のテスト用)
    fn dummy(bpm: f64, bars: usize) -> Arc<Song> {
        let spb = (60.0 * SR / bpm).round() as u64;
        let total = spb * 4 * bars as u64;
        Arc::new(Song::new(
            format!("{bpm}"),
            Genre::House.id(),
            RenderMeta {
                sample_rate: SAMPLE_RATE,
                total_frames: total,
                bars: (0..=bars as u64).map(|i| i * spb * 4).collect(),
                beats: (0..bars as u64 * 4).map(|i| i * spb).collect(),
                sections: vec![SectionMark {
                    kind: crate::score::SectionKind::Outro,
                    name: String::new(),
                    bar: bars as u32 - 7,
                    bars: 8,
                    start: 0,
                    end: 0,
                }],
                tempo: vec![TempoMark { frame: 0, bpm }],
                keys: vec![KeyMark {
                    frame: 0,
                    root: crate::score::Root::parse("A").unwrap(),
                    scale: crate::score::Scale::Minor,
                }],
                mood: None,
            },
            vec![],
        ))
    }

    fn planned(a: f64, b: f64, forced: Option<TransitionKind>, seed: u64) -> Plan {
        let mut dj = Dj::new(seed);
        dj.push(dummy(a, 64));
        dj.push(dummy(b, 64));
        dj.set_transition(forced);
        let (a, b) = (dj.cur.clone().unwrap(), dj.next.clone().unwrap());
        dj.choose(&a, &b)
    }

    #[test]
    fn plan_respects_tempo_compatibility() {
        use TransitionKind as K;
        let kinds = |a, b| {
            (0..300)
                .map(|s| planned(a, b, None, s).kind)
                .collect::<Vec<_>>()
        };
        // 差 3% (伸縮で寄せ切れる): ロングミックスも選ばれ、フレーズ (8 小節) 境界から始まり、8 小節境界で終わる
        // (作曲のセクションは 8 / 16 / 32 小節なので、A の繋ぎの始まり・終わりと B の入りのフレーズが揃う)
        let k = kinds(128.0, 132.0);
        assert!(k.contains(&K::LongMix) && k.contains(&K::Cut));
        let p = planned(128.0, 132.0, Some(K::LongMix), 0);
        assert_eq!((p.bar % 8, p.len, p.m), (0, 16, 1.0));
        assert!(p.bar + p.len <= 64);
        let p = planned(128.0, 132.0, Some(K::FilterSweep), 0);
        assert_eq!((p.bar % 8, p.len % 8), (0, 0));
        // 差が大きいと重ねる種類は選ばれない。指定しても別の種類になる
        let k = kinds(140.0, 100.0);
        assert!(!k.iter().any(|k| k.overlaps()), "{k:?}");
        assert!(!planned(140.0, 100.0, Some(K::LongMix), 0).kind.overlaps());
        // 倍テンポ関係 (140 と 72) はロングミックスできる (B は A の 1 拍で半拍進む)
        let p = planned(140.0, 72.0, Some(K::LongMix), 0);
        assert_eq!((p.kind, p.m), (K::LongMix, 0.5));
        // 外から指定した種類はそのまま使う。カット系は outro の頭 (57 小節目) で切り替える
        let p = planned(128.0, 132.0, Some(K::EchoOut), 0);
        assert_eq!((p.kind, p.bar), (K::EchoOut, 55));
        assert_eq!(planned(128.0, 132.0, Some(K::Cut), 0).bar, 56);
    }

    fn songs() -> &'static (Arc<Song>, Arc<Song>) {
        static S: OnceLock<(Arc<Song>, Arc<Song>)> = OnceLock::new();
        S.get_or_init(|| {
            let r = |y: &str| Arc::new(Song::render(&Score::from_yaml(y).unwrap()).unwrap());
            (r(NEON), r(SUNSET))
        })
    }

    /// 全種類 + roll のループ長 1 / 2 / 4 小節
    fn variants() -> Vec<(TransitionKind, Option<usize>)> {
        let mut v: Vec<_> = TransitionKind::ALL.iter().map(|&k| (k, None)).collect();
        v.extend([1, 2, 4].map(|n| (TransitionKind::Roll, Some(n))));
        v
    }

    /// A の終盤から始めて、トランジション + B の 4 秒までを出す
    fn mix(kind: TransitionKind, loop_bars: Option<usize>) -> (Vec<f32>, TransitionRecord) {
        let (a, b) = songs();
        let mut dj = Dj::new(3);
        dj.set_transition(Some(kind));
        dj.loop_bars = loop_bars;
        dj.push(a.clone());
        dj.seek(a.meta.bars[a.mix_out_bar() - 10] as f64);
        dj.push(b.clone());
        let mut pcm = vec![];
        let mut buf = vec![0f32; 1024];
        let mut tail = 0;
        while tail < 4 * 48000 {
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
            if dj.completed() > 0 {
                tail += 512;
            }
        }
        (pcm, dj.last_transition().unwrap())
    }

    #[test]
    fn every_transition_is_clean() {
        let (a, b) = songs();
        let src = pcm_stats(&a.pcm).click.max(pcm_stats(&b.pcm).click);
        for (kind, lb) in variants() {
            let (pcm, rec) = mix(kind, lb);
            assert_eq!(rec.kind, kind);
            if let Some(n) = lb {
                assert_eq!(rec.loop_bars, n);
            }
            let kind = rec.label();
            let s = pcm_stats(&pcm);
            assert_eq!(s.non_finite, 0, "{kind}");
            assert!(s.peak <= CEILING, "{kind}: peak {}", s.peak);
            // 無音とクリックはトランジションの前後 1 秒で見る
            let near =
                pcm_stats(&pcm[(rec.start - 48_000) as usize * 2..(rec.end + 48_000) as usize * 2]);
            assert!(
                near.longest_quiet < 0.1,
                "{kind}: 無音 {:.2} 秒",
                near.longest_quiet
            );
            assert!(
                near.click <= src,
                "{kind}: クリック {} (元の曲 {src})",
                near.click
            );
        }
    }

    /// スクラッチの最後の回転: 小節の最後の約 1.1 拍で、逆に弾いた速さが直線で 0 まで落ち、止まった所で B が入る。
    /// それより前のこすりは変わらない
    #[test]
    fn scratch_last_spin_slows_to_stop() {
        let speed = |x: f64, bl: f64| (scratch(x + 1e-6, bl) - scratch(x - 1e-6, bl)) / 2e-6;
        for bl in [4.0, 3.0] {
            let s = bl - SPIN;
            assert!((1.05..=1.15).contains(&SPIN));
            // こすりの最後は山 (速度 0) で、そこから弾く
            if bl == 4.0 {
                assert!(speed(s - 1e-4, bl).abs() < 0.01);
                for i in 0..280 {
                    let x = i as f64 * 0.01;
                    assert_eq!(scratch(x, bl), rub(x), "{x}");
                }
            }
            assert!((speed(s + 1e-4, bl) - SPIN_SPEED).abs() < 0.01);
            let mut last = f64::MAX;
            for i in 1..=100 {
                let v = speed(s + SPIN * i as f64 / 100.0 - 1e-5, bl).abs();
                assert!(v < last, "{bl}: {i}");
                last = v;
            }
            assert!(last < 0.01, "{bl}: 最後の速さ {last}");
        }
        // B は小節頭 (A が止まった所) で入る
        let (a, _) = songs();
        let (_, bl, enter, _) = span(TransitionKind::Scratch, a, a.mix_out_bar() - 1, 0);
        assert_eq!(enter, bl);
    }

    /// ロールは 2 小節のループから (2 → 1 → 1/2 → 1/4 → … 小節)。2 小節が取れない位置だけ 1 小節
    #[test]
    fn roll_starts_from_two_bars() {
        use TransitionKind as K;
        for seed in 0..20 {
            assert_eq!(planned(128.0, 132.0, Some(K::Roll), seed).len, 2);
        }
        let lens: Vec<f64> = roll_phases(2, false).iter().map(|p| p.0).collect();
        assert_eq!(lens, [2.0, 1.0, 0.5, 0.25, 0.125, 0.0625]);
        let (_, rec) = mix(K::Roll, None);
        assert_eq!(rec.loop_bars, 2);
    }

    #[test]
    fn beats_line_up() {
        let (a, b) = (
            Score::from_yaml(NEON).unwrap(),
            Score::from_yaml(SUNSET).unwrap(),
        );
        for (kind, lb) in variants() {
            let r = verify_alignment(&a, &b, kind, lb, TempoMode::Auto).unwrap();
            assert!(r.max_offset_ms < 1.5, "{r:?}");
            if kind.overlaps() {
                assert!(r.checked >= 16, "{r:?}");
            }
        }
    }

    /// 窓 `win` フレームの RMS (dB、L/R の平均パワー) の列 (10 ms おき)。[from, to) に収まる窓だけ
    fn rms_db(pcm: &[f32], from: usize, to: usize, win: usize) -> Vec<f32> {
        let to = to.min(pcm.len() / 2);
        let mut acc = vec![0f64; to + 1 - from.min(to)];
        for i in from..to {
            let (l, r) = (pcm[i * 2] as f64, pcm[i * 2 + 1] as f64);
            acc[i + 1 - from] = acc[i - from] + (l * l + r * r) / 2.0;
        }
        (0..)
            .map(|k| k * 480)
            .take_while(|&o| o + win < acc.len())
            .map(|o| (10.0 * ((acc[o + win] - acc[o]) / win as f64).max(1e-12).log10()) as f32)
            .collect()
    }

    /// 繋ぎの音量の変化 (dB): 繋ぎの区間 (開始〜終了 + B の 2 小節) の 400 ms / 50 ms 窓の RMS の最大が、
    /// 繋ぎの前 4 小節の最大からどれだけ上がるか (跳ね)、400 ms の最小がどれだけ下がるか (落ち込み)、区間の peak
    fn loudness_jump(pcm: &[f32], rec: &TransitionRecord) -> (f32, f32, f32, f32) {
        let bar = |bpm: f64| (4.0 * 60.0 / bpm * SR) as usize;
        let (s, e) = (rec.start as usize, rec.end as usize + 2 * bar(rec.bpm.1));
        let pre = s - 4 * bar(rec.bpm.0);
        let max = |v: Vec<f32>| v.into_iter().fold(f32::MIN, f32::max);
        let min = |v: Vec<f32>| v.into_iter().fold(f32::MAX, f32::min);
        let (w4, w05) = (19_200, 2_400);
        let base = max(rms_db(pcm, pre, s, w4));
        let peak = pcm[s * 2..(e * 2).min(pcm.len())]
            .iter()
            .fold(0f32, |m, x| m.max(x.abs()));
        (
            max(rms_db(pcm, s, e, w4)) - base,
            max(rms_db(pcm, s, e, w05)) - max(rms_db(pcm, pre, s, w05)),
            min(rms_db(pcm, s, e, w4)) - base,
            peak,
        )
    }

    /// `a` の繋ぎ (種類を固定) を、最も早い繋ぎの 6 小節前から B の 2 小節後まで回す
    fn mix_pair(
        a: &Arc<Song>,
        b: &Arc<Song>,
        kind: TransitionKind,
        skip: bool,
    ) -> (Vec<f32>, TransitionRecord) {
        let mut dj = Dj::new(3);
        dj.set_transition(Some(kind));
        dj.push(a.clone());
        let from = if skip {
            a.mix_out_bar() - 20
        } else {
            a.earliest_mix_bar() - 6
        };
        dj.seek(a.meta.bars[from] as f64);
        dj.push(b.clone());
        let (mut pcm, mut buf, mut tail) = (vec![], vec![0f32; 1024], 0);
        if skip {
            // 8 小節聞かせてからスキップする
            pcm.resize(
                (a.meta.bars[from + 8] - a.meta.bars[from]) as usize * 2,
                0.0,
            );
            dj.process(&mut pcm);
            dj.skip();
        }
        let tail_len = 3 * (4.0 * 60.0 / b.meta.bpm_at(0) * SR) as usize;
        while tail < tail_len {
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
            if dj.completed() > 0 {
                tail += 512;
            }
        }
        (pcm, dj.last_transition().unwrap())
    }

    /// 繋ぎの音量の跳ねの上限 (dB、400 ms 窓の RMS)
    const MAX_JUMP_DB: f32 = 1.5;

    /// reverb_out / echo_out の繋ぎで、余韻と B の入りが重なっても音量が跳ねない (スキップでも同じ)
    #[test]
    fn tail_transitions_keep_loudness() {
        let (a, b) = songs();
        for kind in [TransitionKind::ReverbOut, TransitionKind::EchoOut] {
            for skip in [false, true] {
                let (pcm, rec) = mix_pair(a, b, kind, skip);
                assert_eq!((rec.kind, rec.skip), (kind, skip));
                let (jump, _, _, _) = loudness_jump(&pcm, &rec);
                assert!(jump <= MAX_JUMP_DB, "{kind} skip={skip}: +{jump:.2} dB");
            }
        }
    }

    /// ロングミックスの EQ は 低 → 高 → 中 の順に入れ替え、2 曲の低域が同時に出るのは 1 拍以内。
    /// 中域の入れ替えが終わると A は無音 (繋ぎの完了)
    #[test]
    fn long_mix_swaps_low_high_mid() {
        let sw = 1.0 / 32.0; // 8 小節の 1 拍
        let steps = 10_000;
        let at = |i: usize| i as f64 / steps as f64;
        // 帯域ごとの (A, B) の実効の倍率 (フェーダー込み)
        let gains = |p: f64, b: usize| {
            let (iso, g0) = long_mix_eq(p, sw);
            (iso[0][b] * g0, iso[1][b] * smooth(ramp(p, 0.0, 0.25)))
        };
        let cross = |b: usize| {
            let i = (0..=steps).find(|&i| {
                let (a, bb) = gains(at(i), b);
                bb >= a
            });
            at(i.unwrap())
        };
        let (lo, mid, hi) = (cross(0), cross(1), cross(2));
        assert!(lo < hi && hi < mid, "低 {lo} 高 {hi} 中 {mid}");
        assert!((0.5..=0.5 + sw).contains(&lo), "低域は中間点で {lo}");
        assert!(mid >= 0.875, "中域は最後 {mid}");
        let both_low = (0..=steps)
            .filter(|&i| {
                let (a, b) = gains(at(i), 0);
                a > 0.1 && b > 0.1
            })
            .count() as f64
            / steps as f64;
        assert!(both_low <= sw, "低域の重なり {both_low}");
        // 開始時の B は低域・中域が無く、高域は控えめ
        let (iso, _) = long_mix_eq(0.0, sw);
        assert_eq!((iso[1][0], iso[1][1]), (0.0, 0.0));
        assert!(iso[1][2] <= 0.25);
        for b in 0..3 {
            assert_eq!(gains(1.0, b).0, 0.0);
        }
        // 繋ぎの区間の音量 (400 ms 窓の RMS) が前の 4 小節から大きく跳ねたり落ちたりしない
        let (a, b) = songs();
        let (pcm, rec) = mix_pair(a, b, TransitionKind::LongMix, false);
        let (jump, _, dip, _) = loudness_jump(&pcm, &rec);
        println!("long_mix: 跳ね {jump:+.2} dB / 落ち込み {dip:+.2} dB");
        assert!(jump <= MAX_JUMP_DB, "+{jump:.2} dB");
        // 旧い順 (B が中高域から入る) で -5.9 dB。中域を最後にしてヘッドルームを固定のままにすると -9.2 dB だった
        assert!(dip >= -7.0, "{dip:.2} dB");
    }

    /// 作曲した曲の組で、種類ごとの繋ぎの音量の変化を表にする。
    /// `cargo test --release -- --ignored --nocapture loudness_report`
    #[test]
    #[ignore]
    fn loudness_report() {
        use crate::compose::{Options, generate};
        use Genre::*;
        let pairs = [
            (House, Trance),
            (Trance, Eurobeat),
            (Edm, House),
            (Eurobeat, Chiptune),
            (Chiptune, Edm),
            (House, Eurobeat),
        ];
        let made: Vec<(Arc<Song>, Arc<Song>)> = std::thread::scope(|sc| {
            let hs: Vec<_> = pairs
                .iter()
                .enumerate()
                .map(|(i, &(ga, gb))| {
                    crate::test_jobs::spawn(sc, move || {
                        let r = |g, seed| {
                            let s = generate(g, seed, &Options::default());
                            Arc::new(Song::render(&s).unwrap())
                        };
                        (r(ga, i as u64 * 7 + 1), r(gb, i as u64 * 7 + 2))
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mut all = vec![songs().clone()];
        all.extend(made);
        println!("組 | 種類 | テンポ | 跳ね 400ms | 跳ね 50ms | 落ち込み 400ms | peak");
        for (a, b) in &all {
            for &kind in &TransitionKind::ALL {
                let (pcm, rec) = mix_pair(a, b, kind, false);
                let (j4, j05, dip, peak) = loudness_jump(&pcm, &rec);
                println!(
                    "{:?}→{:?} | {}{} | {:.0}→{:.0} | {j4:+.2} | {j05:+.2} | {dip:+.2} | {peak:.3}",
                    a.genre,
                    b.genre,
                    rec.label(),
                    rec.wanted
                        .map_or(String::new(), |w| format!(" ({w} の代わり)")),
                    rec.bpm.0,
                    rec.bpm.1,
                );
                if kind == TransitionKind::ReverbOut {
                    // 開始の 4 小節前から 0.5 秒おきの 400 ms RMS
                    let bar = (4.0 * 60.0 / rec.bpm.0 * SR) as usize;
                    let v = rms_db(&pcm, rec.start as usize - 4 * bar, pcm.len() / 2, 19_200);
                    let line: Vec<String> =
                        v.iter().step_by(50).map(|d| format!("{d:.1}")).collect();
                    println!(
                        "    開始 {:.1} 秒 / B 入り {:.1} 秒 (列の頭から): {}",
                        (4 * bar) as f64 / SR,
                        (4 * bar + (rec.enter - rec.start) as usize) as f64 / SR,
                        line.join(" ")
                    );
                }
            }
        }
    }

    /// デッキ B の読み出しをわざと 10 ms ずらすと、どの種類でもずれとして出る
    #[test]
    fn detects_shifted_entry() {
        let (a, b) = (
            Score::from_yaml(NEON).unwrap(),
            Score::from_yaml(SUNSET).unwrap(),
        );
        let song = |s: &Score| {
            let meta = crate::render::Renderer::new(s).unwrap().meta().clone();
            Arc::new(Song::new(String::new(), s.genre, meta, vec![]))
        };
        let kicks = crate::compose::kick_beats(&b);
        for (kind, lb) in variants() {
            for ms in [-10.0, 10.0] {
                let r = measure_alignment(
                    song(&a),
                    song(&b),
                    &kicks,
                    kind,
                    lb,
                    ms / 1000.0 * SR,
                    &|_| {},
                )
                .unwrap();
                assert!((r.max_offset_ms - 10.0).abs() < 0.5, "{ms} ms: {r:?}");
            }
        }
    }

    #[test]
    fn holds_with_loop_until_next_song_arrives() {
        let (a, b) = songs();
        let mut dj = Dj::new(5);
        dj.push(a.clone());
        dj.seek(a.meta.bars[a.mix_out_bar() - 1] as f64);
        let mut buf = vec![0f32; 48000 * 2 * 4];
        dj.process(&mut buf); // 1 小節 (約 1.7 秒) 後にループへ入り、そのまま待つ
        let info = dj.transition_info().unwrap();
        assert!(info.waiting && info.kind == TransitionKind::Roll);
        // ミックスアウト位置は 4 小節境界なので 4 小節ループで待つ
        assert_eq!((a.mix_out_bar() % 4, info.loop_bars), (0, 4));
        assert!(dj.needs_next() && dj.secs_until_needed() == 0.0);
        assert!(pcm_stats(&buf).longest_quiet < 0.1);
        dj.push(b.clone());
        for _ in 0..4 {
            dj.process(&mut buf);
        }
        assert_eq!(dj.completed(), 1);
        assert!(Arc::ptr_eq(dj.now_playing().unwrap().0, b));
        assert!(dj.last_transition().unwrap().waited);
    }

    /// 待ちのループ (4 小節) の途中で次の曲が届いたら、ループの頭から 2 → 1 → … と詰めて繋ぐ。
    /// 継ぎ目にクリックや無音が無く、B は A の拍の整数倍の位置に入る
    #[test]
    fn waiting_loop_is_clean() {
        let (a, b) = songs();
        let mut dj = Dj::new(5);
        dj.push(a.clone());
        dj.seek(a.meta.bars[a.mix_out_bar() - 1] as f64);
        let mut pcm = vec![0f32; 48000 * 2 * 9];
        dj.process(&mut pcm); // 4 小節ループを 1 周強
        dj.push(b.clone());
        let mut buf = vec![0f32; 1024];
        while dj.completed() == 0 {
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
        }
        let rec = dj.last_transition().unwrap();
        assert!(rec.waited && rec.loop_bars == 4, "{rec:?}");
        let src = pcm_stats(&a.pcm).click;
        let s = pcm_stats(&pcm);
        assert!(
            s.click <= src && s.longest_quiet < 0.1 && s.peak <= CEILING,
            "{s:?}"
        );
        // ループの頭 (待ちに入った位置) から B の入りまでは A の 4 小節の整数倍
        let spb = 60.0 * SR / rec.bpm.0;
        let bars = (rec.enter - rec.start) as f64 / spb / 4.0;
        assert!((bars - bars.round()).abs() < 0.01, "{bars}");
    }

    /// 長時間の安定性: 2 曲を巡回させてランダムな種類で 60 回繋ぐ (各曲はミックスアウトの少し前から再生)。
    /// `cargo test --release -- --ignored soak` で実行する
    #[test]
    #[ignore]
    fn soak() {
        let (a, b) = songs();
        let mut dj = Dj::new(11);
        dj.push(a.clone());
        let mut buf = vec![0f32; 4096];
        let mut seen = std::collections::HashSet::new();
        while dj.completed() < 60 {
            if dj.needs_next() {
                let n = if dj.completed().is_multiple_of(2) {
                    b
                } else {
                    a
                };
                let (cur, _) = dj.now_playing().unwrap();
                let cur = cur.clone();
                dj.seek(cur.meta.bars[cur.mix_out_bar().saturating_sub(10)] as f64);
                dj.push(n.clone());
            }
            dj.process(&mut buf);
            let s = pcm_stats(&buf);
            assert!(s.non_finite == 0 && s.peak <= CEILING, "{s:?}");
            if let Some(t) = dj.transition_info() {
                assert!(!t.waiting, "次の曲を渡しているのにループで待っている");
                seen.insert(t.kind);
            }
        }
        eprintln!("{} 回、{} 種類: {seen:?}", dj.completed(), seen.len());
        assert!(seen.len() >= 6);
    }

    /// 作曲した曲のメタデータだけの Song (PCM 無し)。
    /// `chained` なら前の曲に重ねる前提で作る (ジャンルは前の曲のテンポに近いもの ([`crate::compose::next_genre`])、
    /// テンポは前の曲からのランダムウォーク)、そうでなければジャンルを順に回してジャンルの範囲のテンポで独立に作る
    fn composed(n: usize, chained: bool) -> Vec<Arc<Song>> {
        use crate::compose::{After, GENRES, Options, generate, next_genre};
        let mut after: Option<After> = None;
        (0..n as u64)
            .map(|i| {
                let opts = Options {
                    after: if chained { after.take() } else { None },
                    ..Options::default()
                };
                let g = match &opts.after {
                    Some(a) => next_genre(&GENRES, Some(a), &[], (i as f64 * 0.618).fract()),
                    None => GENRES[i as usize % GENRES.len()],
                };
                let s = generate(g, i * 31 + 5, &opts);
                after = Some(After::of(&s));
                let r = crate::render::Renderer::new(&s).unwrap();
                Arc::new(Song::new(s.title, s.genre, r.meta().clone(), vec![]))
            })
            .collect()
    }

    /// 作曲した曲を順に繋いだときの自動選択の分布 (次の曲は間に合っている前提)。
    /// 種類ごとの回数、同じ種類が続いた回数、roll のループ長 (1 / 2 / 4 小節) ごとの回数
    fn distribution(songs: &[Arc<Song>], rounds: usize) -> ([usize; 7], usize, [usize; 3]) {
        let mut dj = Dj::new(7);
        let (mut count, mut repeats, mut loops) = ([0; 7], 0, [0; 3]);
        for i in 0..rounds {
            let (a, b) = (&songs[i % songs.len()], &songs[(i + 1) % songs.len()]);
            dj.pos = 0.0;
            let p = dj.choose(a, b);
            count[TransitionKind::ALL
                .iter()
                .position(|&x| x == p.kind)
                .unwrap()] += 1;
            if p.kind == TransitionKind::Roll {
                loops[p.len.ilog2() as usize] += 1;
            }
            repeats += usize::from(dj.last_kind == Some(p.kind));
            dj.last_kind = Some(p.kind);
        }
        (count, repeats, loops)
    }

    /// 前の曲に合わせて作曲した曲 (5 ジャンル) を 500 回繋ぐ: 重なる種類が 4〜5 割、どの種類も 27% 以下、
    /// cut / roll は少なめ、同じ種類は続かない、roll のループ長は 2 小節
    #[test]
    fn auto_choice_is_balanced() {
        use TransitionKind as K;
        let songs = composed(50, true);
        let (c, rep, _) = distribution(&songs, 500);
        let share = |k: K| c[K::ALL.iter().position(|&x| x == k).unwrap()] as f64 / 500.0;
        let overlap = share(K::LongMix) + share(K::FilterSweep);
        assert!((0.4..=0.5).contains(&overlap), "{c:?}");
        assert!(
            K::ALL.iter().all(|&k| share(k) <= 0.27 && share(k) > 0.03),
            "{c:?}"
        );
        assert!(share(K::Cut) < 0.1 && share(K::Roll) < 0.12, "{c:?}");
        assert_eq!(rep, 0);
        let mut dj = Dj::new(3);
        let lens: std::collections::BTreeSet<usize> = (0..60)
            .map(|i| {
                dj.forced = Some(K::Roll);
                dj.choose(&songs[i % 50], &songs[(i + 1) % 50]).len
            })
            .collect();
        assert_eq!(lens.into_iter().collect::<Vec<_>>(), [2]);
    }

    /// `cargo test --release -- --ignored --nocapture kind_distribution` で分布の表を出す
    #[test]
    #[ignore]
    fn kind_distribution() {
        for (label, fixed) in [("独立に作曲", false), ("前の曲に合わせて作曲", true)]
        {
            let songs = composed(50, fixed);
            let (c, rep, l) = distribution(&songs, 500);
            eprintln!("{label} (500 回、連続 {rep} 回、roll のループ 1/2/4 小節: {l:?})");
            for (k, n) in TransitionKind::ALL.iter().zip(c) {
                eprintln!("  {:<12} {:>4} {:>5.1}%", k.name(), n, n as f64 / 5.0);
            }
        }
    }

    #[test]
    fn waveform_peaks_and_low_band() {
        // 0.5 秒の 50 Hz (振幅 0.5) → 0.5 秒の 5 kHz (振幅 0.25)
        let n: usize = 48_000;
        let pcm: Vec<f32> = (0..n)
            .flat_map(|i| {
                let t = i as f32 / SR as f32;
                let x = if i < n / 2 {
                    0.5 * (std::f32::consts::TAU * 50.0 * t).sin()
                } else {
                    0.25 * (std::f32::consts::TAU * 5000.0 * t).sin()
                };
                [x, x]
            })
            .collect();
        let w = Waveform::new(&pcm, &dummy(120.0, 8).meta);
        assert_eq!(w.peaks.len(), n.div_ceil(WAVE_STEP));
        let lo = w.peak(4000.0, 20_000.0);
        let hi = w.peak(30_000.0, 46_000.0);
        assert!(lo[0] > 0.99 && lo[1] > 0.8, "{lo:?}");
        assert!((hi[0] - 0.5).abs() < 0.01 && hi[1] < 0.02, "{hi:?}");
        assert_eq!(w.peak(-5000.0, -1.0), [0.0; 2]);
        assert_eq!(w.peak(1e7, 2e7), [0.0; 2]);
    }

    /// 波形表示のデッキ A / B が実時間で揃う: トランジション開始前は A の OUT (エコー系は END) と
    /// B の IN が同じ時間後に再生ヘッドへ来る、トランジション中は両デッキの拍が同じ時刻に来る、
    /// 完了後は B がそのまま A になる
    #[test]
    fn deck_views_line_up_in_real_time() {
        use TransitionKind as K;
        for (ta, tb, kind) in [
            (128.0, 132.0, K::LongMix),
            (140.0, 72.0, K::LongMix),
            (128.0, 132.0, K::FilterSweep),
            (128.0, 132.0, K::Cut),
            (128.0, 132.0, K::EchoOut),
            (128.0, 132.0, K::Roll),
        ] {
            let (a, b) = (dummy(ta, 64), dummy(tb, 64));
            let mut dj = Dj::new(1);
            dj.set_transition(Some(kind));
            dj.loop_bars = Some(4);
            dj.push(a.clone());
            dj.seek(a.meta.bars[44] as f64);
            dj.push(b.clone());
            let mut buf = vec![0f32; 2 * 1024];
            dj.process(&mut buf);
            // 秒に直した「再生ヘッドに来るまでの時間」
            let secs = |d: &DeckView, f: f64| (f - d.frame) / d.speed / SR;
            let (mut before, mut during, mut last_b) = (0, 0, None::<DeckView>);
            while dj.completed() == 0 {
                let [Some(va), vb] = dj.view() else { panic!() };
                let vb = vb.expect("B の予定");
                let info = dj.transition_info().unwrap();
                assert_eq!(info.kind, kind);
                let lines_up = if matches!(kind, K::EchoOut) { 1 } else { 0 };
                if !info.active {
                    let t_out = secs(&va, va.cues[lines_up].0);
                    let t_in = secs(&vb, vb.cues[0].0);
                    // roll は OUT (次のセクションの頭) から 4 小節ループ (4 → 2 → 1 → 1 小節分の詰め) の 8 小節後に B が入る
                    let lag = if kind == K::Roll {
                        assert_eq!(info.loop_bars, 4);
                        8.0 * 4.0 * 60.0 / (ta * va.speed)
                    } else {
                        0.0
                    };
                    assert!((t_out + lag - t_in).abs() < 1e-3, "{kind} {t_out} {t_in}");
                    if lines_up == 0 {
                        assert!((t_out - info.starts_in).abs() < 0.03, "{t_out} {info:?}");
                    }
                    before += 1;
                } else if vb.frame > 0.0 {
                    // B の再生ヘッド前後 4 拍の各拍に、同じ時刻の A の拍がある (倍テンポなら 1 つおき)
                    for &fb in vb
                        .wave
                        .beats
                        .iter()
                        .filter(|&&f| (f as f64 - vb.frame).abs() < 4.0 * 60.0 * SR / tb)
                    {
                        let t = secs(&vb, fb as f64);
                        if va.frame + t * va.speed * SR > *va.wave.beats.last().unwrap() as f64 {
                            continue; // A の曲の終わりより先
                        }
                        let near = va
                            .wave
                            .beats
                            .iter()
                            .map(|&f| (secs(&va, f as f64) - t).abs())
                            .fold(f64::INFINITY, f64::min);
                        assert!(near < 0.002, "{kind}: {near} 秒ずれ");
                    }
                    during += 1;
                }
                last_b = Some(vb);
                dj.process(&mut buf);
            }
            assert!(
                before > 100 && (during > 100 || !kind.overlaps()),
                "{kind} {before} {during}"
            );
            // 完了後: B が A に繰り上がり、位置は続いている
            let [Some(va), _] = dj.view() else { panic!() };
            let lb = last_b.unwrap();
            assert!(Arc::ptr_eq(&va.wave, &b.wave));
            let expect = lb.frame + 1024.0 * lb.speed;
            assert!(
                (va.frame - expect).abs() < 1024.0 * 0.1,
                "{kind} {} {expect}",
                va.frame
            );
        }
    }

    /// スキップ: A を `at` まで流してからスキップし、トランジション + B の 2 秒までを出す。
    /// (出力, 記録, スキップした出力フレーム, 開始前のデッキ表示の OUT / IN が揃っていたか)
    fn skip_mix(
        kind: Option<TransitionKind>,
        at: f64,
        seed: u64,
    ) -> (Vec<f32>, TransitionRecord, u64, bool) {
        let (a, b) = songs();
        let mut dj = Dj::new(seed);
        dj.set_transition(kind);
        dj.push(a.clone());
        dj.seek(at);
        dj.push(b.clone());
        dj.skip();
        let skipped = dj.frames_out();
        let (mut pcm, mut buf, mut tail, mut lined_up) = (vec![], vec![0f32; 512], 0, true);
        while tail < 2 * 48000 {
            if let Some(i) = dj.transition_info()
                && !i.active
            {
                // 開始前: A の OUT (エコー系は END) と B の IN が同じ時間後に再生ヘッドに来る
                // (roll / エコー系 / スクラッチは B がループや 1 小節の後に入る分ずれる)
                let [Some(va), Some(vb)] = dj.view() else {
                    panic!()
                };
                let secs = |d: &DeckView, f: f64| (f - d.frame) / d.speed / SR;
                let k = usize::from(matches!(
                    i.kind,
                    TransitionKind::EchoOut | TransitionKind::ReverbOut
                ));
                let p = dj.plan.unwrap();
                let (_, _, enter, _) = span(p.kind, a, p.bar, p.len);
                let lag = match i.kind {
                    TransitionKind::Scratch | TransitionKind::Roll => {
                        enter * 60.0 / (a.meta.bpm_at(a.meta.bars[p.bar]) * va.speed)
                    }
                    _ => 0.0,
                };
                lined_up &= (secs(&va, va.cues[k].0) + lag - secs(&vb, vb.cues[0].0)).abs() < 1e-3;
                assert!(i.skip);
            }
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
            if dj.completed() > 0 {
                tail += 256;
            }
        }
        (pcm, dj.last_transition().unwrap(), skipped, lined_up)
    }

    /// スキップでも指定した種類で繋ぐ (曲頭付近・途中・予定の開始直前)。開始は次の小節頭 (1 小節以内)、
    /// 重なる種類はスキップ用に 8 小節。クリック・無音・クリップが無く、開始前の波形表示が揃う
    #[test]
    fn skip_keeps_forced_kind() {
        use TransitionKind as K;
        let (a, b) = songs();
        let src = pcm_stats(&a.pcm).click.max(pcm_stats(&b.pcm).click);
        let bar = |i: usize| a.meta.bars[i] as f64;
        let bar_len = bar(1) - bar(0);
        for kind in K::ALL {
            for at in [
                2000.0,                            // 曲頭付近
                bar(9) + 0.37 * bar_len,           // 途中
                bar(a.earliest_mix_bar()) - 900.0, // 通常の予定の開始直前
            ] {
                let (pcm, rec, skipped, lined_up) = skip_mix(Some(kind), at, 4);
                let what = format!("{kind} @ {at}");
                // 開始直前のスキップでは A を寄せる時間が無く、140 → 132 BPM は A・B の伸縮 (±5%) で 0.25 BPM 以内に
                // 寄らないので重ねない (近い種類にする)
                let late = at == bar(a.earliest_mix_bar()) - 900.0;
                let want = match kind {
                    K::LongMix if late => (K::ReverbOut, Some(kind)),
                    K::FilterSweep if late => (K::EchoOut, Some(kind)),
                    _ => (kind, None),
                };
                assert_eq!(
                    (rec.kind, rec.wanted, rec.skip),
                    (want.0, want.1, true),
                    "{what}"
                );
                assert!(!rec.waited, "{what}");
                let wait = (rec.start - skipped) as f64;
                assert!(wait <= bar_len, "{what}: 開始まで {wait}");
                if rec.kind.overlaps() {
                    let bars = (rec.end - rec.start) as f64 / bar_len;
                    assert!((bars - 8.0).abs() < 0.5, "{what}: {bars} 小節");
                }
                if kind == K::Roll {
                    assert!(rec.loop_bars <= 2, "{what}");
                }
                assert!(lined_up, "{what}: 波形表示がずれている");
                let s = pcm_stats(&pcm);
                assert!(s.non_finite == 0 && s.peak <= CEILING, "{what}: {s:?}");
                let lo = (rec.start.saturating_sub(48_000) - skipped) as usize * 2;
                let hi = ((rec.end + 48_000 - skipped) as usize * 2).min(pcm.len());
                let near = pcm_stats(&pcm[lo..hi]);
                assert!(
                    near.longest_quiet < 0.1,
                    "{what}: 無音 {}",
                    near.longest_quiet
                );
                // 重ねる種類では A が伸縮で数サンプル (公称位置から 0.1 ms 程度) ずれて B と重なるので、元の曲の立ち上がりの
                // 段差の比がわずかに変わる (継ぎ目のクリックは数倍になる)。2% の余裕を見る。
                // B も伸縮して入る重ねる種類 (A・B とも公称位置から最大 10 ms ずれて読む) は 8%: 曲頭付近からの long_mix
                // (半々の歩み寄りを入れる前の A 0.98 倍・B 1.025 倍) で 8.81 (元 8.40、1.05 倍) になる所は、繋ぎの 88% の位置の A の立ち上がり
                // (元の曲で段差 0.099・比 7.1) で、出力の段差は 0.058 と元より小さく、前後 3000 フレームに A・B どちらの
                // 継ぎ目も無い (周りの B の波形が伸縮の分だけずれて、比の分母が変わったもの)。B を伸縮しないと 7.06
                let tol = if rec.kind.overlaps() { 1.08 } else { 1.02 };
                assert!(
                    near.click <= src * tol,
                    "{what}: クリック {} (元 {src})",
                    near.click
                );
            }
        }
    }

    /// 自動のスキップ: 通常時とほぼ同じ割合で 7 種類が出る (重なる種類も選ぶ)。同じ種類は続かず、
    /// どれも次の小節頭 (1 小節以内) から始まり、重なる種類は 4 小節、roll は 1 / 2 小節ループ
    #[test]
    fn skip_auto_is_balanced() {
        use TransitionKind as K;
        let songs = composed(50, true);
        let (normal, _, _) = distribution(&songs, 500);
        let mut dj = Dj::new(7);
        let (mut count, mut repeats, mut r) = ([0usize; 7], 0, 12345u64);
        for i in 0..500 {
            let (a, b) = (&songs[i % 50], &songs[(i + 1) % 50]);
            // 予定のトランジションが始まる前のどこか
            r = r
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = (r >> 11) as f64 / (1u64 << 53) as f64;
            dj.pos = u * a.meta.bars[a.earliest_mix_bar()] as f64;
            dj.skip = true;
            let p = dj.choose(a, b);
            let bar_len = (a.meta.bars[1] - a.meta.bars[0]) as f64;
            assert!(p.at >= dj.pos && p.at - dj.pos <= bar_len * 1.01, "{p:?}");
            assert!(p.skip && p.wanted.is_none());
            match p.kind {
                K::LongMix | K::FilterSweep => assert_eq!(p.len, 4),
                K::Roll => assert!(p.len <= 2),
                _ => {}
            }
            count[K::ALL.iter().position(|&x| x == p.kind).unwrap()] += 1;
            repeats += usize::from(dj.last_kind == Some(p.kind));
            dj.last_kind = Some(p.kind);
        }
        eprintln!("スキップ {count:?} / 通常 {normal:?}");
        assert_eq!(repeats, 0);
        for (k, (&c, &n)) in K::ALL.iter().zip(count.iter().zip(&normal)) {
            let (c, n) = (c as f64 / 500.0, n as f64 / 500.0);
            assert!((c - n).abs() <= 0.06, "{k}: スキップ {c} / 通常 {n}");
        }
    }

    /// 指定の種類が本当に成立しないときだけ近い種類にする (表示用に指定された種類を残す)
    #[test]
    fn skip_falls_back_only_when_impossible() {
        use TransitionKind as K;
        let plan = |ta: f64, tb: f64, k: K, bar: f64| {
            let mut dj = Dj::new(1);
            dj.push(dummy(ta, 64));
            dj.push(dummy(tb, 64));
            dj.set_transition(Some(k));
            let (a, b) = (dj.cur.clone().unwrap(), dj.next.clone().unwrap());
            dj.pos = bar * (a.meta.bars[1] as f64);
            dj.skip = true;
            dj.choose(&a, &b)
        };
        // テンポが合わない (140 と 100) 重なる種類 → 残響で抜く種類
        let p = plan(140.0, 100.0, K::LongMix, 10.5);
        assert_eq!(
            (p.kind, p.wanted, p.bar),
            (K::ReverbOut, Some(K::LongMix), 11)
        );
        // フィルタスイープの代わりは、テンポが離れているのでエコー (A のテンポで刻む) ではなくリバーブ
        let p = plan(140.0, 100.0, K::FilterSweep, 10.5);
        assert_eq!((p.kind, p.wanted), (K::ReverbOut, Some(K::FilterSweep)));
        // 合っていれば曲の後半でも重ねる。残りが 8 小節に足りなければ 4 小節
        let p = plan(128.0, 132.0, K::LongMix, 58.2);
        assert_eq!((p.kind, p.len, p.bar, p.wanted), (K::LongMix, 4, 59, None));
        // 最後の小節: 1 小節かける種類は取れないのでカット
        let p = plan(128.0, 132.0, K::EchoOut, 63.5);
        assert_eq!((p.kind, p.wanted), (K::Cut, Some(K::EchoOut)));
        // roll はどの小節頭からでも (1 小節ループ)
        let p = plan(128.0, 132.0, K::Roll, 4.5);
        assert_eq!((p.kind, p.bar, p.wanted), (K::Roll, 5, None));
        assert_eq!(p.len, 1);
    }

    /// 次の曲がレンダリング中にスキップ: 今の曲をそのまま流して待ち (ループにしない)、届いたら次の小節頭から
    /// 指定の種類で繋ぐ。トランジション中のスキップは無視する
    #[test]
    fn skip_while_rendering_and_during_transition() {
        use TransitionKind as K;
        let (a, b) = songs();
        let mut dj = Dj::new(2);
        // 待ちの動きを見る。伸縮すると、届いてすぐ繋ぐ 140 → 132 BPM は寄せる時間が無く重ねられない
        // (skip_keeps_forced_kind)
        dj.tempo = TempoMode::Off;
        dj.set_transition(Some(K::FilterSweep));
        dj.push(a.clone());
        dj.seek(a.meta.bars[8] as f64);
        dj.skip();
        assert!(dj.skip_waiting() && dj.secs_until_needed() == 0.0);
        assert!(dj.transition_info().is_none());
        let mut buf = vec![0f32; 2 * 48000 * 3];
        dj.process(&mut buf);
        assert!(
            dj.tr.is_none() && dj.skip_waiting(),
            "待つ間は今の曲をそのまま流す"
        );
        dj.push(b.clone());
        assert!(!dj.skip_waiting());
        let mut small = vec![0f32; 512];
        dj.process(&mut small);
        let i = dj.transition_info().unwrap();
        assert!(i.skip && !i.active && i.kind == K::FilterSweep, "{i:?}");
        assert!(i.starts_in <= 60.0 * 4.0 / 138.0 + 0.01, "{i:?}");
        // 進行中のスキップは無視 (予定も種類も変わらない)
        while !dj.transition_info().unwrap().active {
            dj.process(&mut small);
        }
        dj.skip();
        assert!(dj.tr.is_some() && dj.plan.is_none());
        while dj.completed() == 0 {
            dj.process(&mut small);
            let s = pcm_stats(&small);
            assert!(s.non_finite == 0 && s.peak <= CEILING);
        }
        let rec = dj.last_transition().unwrap();
        assert!(
            rec.skip && rec.kind == K::FilterSweep && !rec.waited,
            "{rec:?}"
        );
        // 完了後はスキップの状態が残らない
        assert!(!dj.skip && !dj.skip_waiting());
    }

    /// スキップを押してから B が主役になるまでの目安 (種類ごと)。
    /// `cargo test --release -- --ignored --nocapture skip_timing` で表を出す
    #[test]
    #[ignore]
    fn skip_timing() {
        let (a, _) = songs();
        let bar_len = (a.meta.bars[1] - a.meta.bars[0]) as f64;
        eprintln!(
            "A {:.0} BPM (1 小節 {:.2} 秒)",
            a.meta.bpm_at(0),
            bar_len / SR
        );
        for kind in TransitionKind::ALL {
            let (mut wait, mut enter, mut end) = (0.0, 0.0, 0.0);
            let n = 8;
            for i in 0..n {
                let at = a.meta.bars[9] as f64 + bar_len * i as f64 / n as f64;
                let (_, rec, sk, _) = skip_mix(Some(kind), at, i);
                wait += (rec.start - sk) as f64 / SR / n as f64;
                enter += (rec.enter - sk) as f64 / SR / n as f64;
                end += (rec.end - sk) as f64 / SR / n as f64;
            }
            eprintln!(
                "  {:<12} 開始まで {wait:.2} 秒 / B が入るまで {enter:.2} 秒 / A が抜けるまで {end:.2} 秒",
                kind.name()
            );
        }
    }

    #[test]
    fn skip_switches_at_next_bar() {
        let (a, b) = songs();
        let mut dj = Dj::new(9);
        // 出力フレームで比べるため伸縮しない (伸縮すると A は歩み寄りで速くなり、早く着く)
        dj.tempo = TempoMode::Off;
        dj.set_transition(Some(TransitionKind::Cut));
        dj.push(a.clone());
        dj.push(b.clone());
        let mut buf = vec![0f32; 2 * 10_000];
        dj.process(&mut buf);
        dj.skip();
        let mut buf = vec![0f32; 2 * 96_000];
        dj.process(&mut buf);
        // 2 小節目の頭 (138 bpm で約 1.74 秒) で切り替わる
        let rec = dj.last_transition().unwrap();
        assert_eq!(rec.start, a.meta.bars[1]);
    }

    /// つかむ: a の 5 小節目から再生し、0.5 秒後につかんで dj を返す (次の曲 b とロングミックスの予定あり)
    fn grabbed() -> (Dj, Vec<f32>) {
        let (a, b) = songs();
        let mut dj = Dj::new(5);
        dj.set_transition(Some(TransitionKind::LongMix));
        dj.push(a.clone());
        dj.seek(a.meta.bars[4] as f64);
        dj.push(b.clone());
        let mut pcm = vec![0f32; 2 * 24_000];
        dj.process(&mut pcm);
        assert!(dj.grab(0.0));
        (dj, pcm)
    }

    /// 1600 フレーム (30 Hz) ごとに `step` フレームずつ `n` 回動かし、出した PCM を足す
    fn drag(dj: &mut Dj, pcm: &mut Vec<f32>, step: f64, n: usize) {
        let mut buf = vec![0f32; 2 * 1600];
        for _ in 0..n {
            dj.scrub_by(step);
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
        }
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    /// つかむ → 戻す (逆再生) → 進める → 止める (無音) → 離す (その位置から 1 倍速)。継ぎ目にクリックが出ない
    #[test]
    fn scrub_follows_pointer() {
        let (a, _) = songs();
        let (mut dj, mut pcm) = grabbed();
        let p0 = dj.pos;
        // 1 秒かけて 3 秒戻す: 位置は下がり続け (逆再生)、音は鳴っている
        let n0 = pcm.len();
        drag(&mut dj, &mut pcm, -0.1 * SR, 30);
        let back = dj.pos;
        assert!(back < p0 - 2.5 * SR, "{} {}", back, p0);
        let mid = &pcm[n0 + 2 * 8000..];
        assert!(rms(mid) > 0.02, "逆再生が鳴っていない {}", rms(mid));
        let mut last = f64::INFINITY;
        let mut buf = vec![0f32; 2 * 400];
        dj.scrub_by(-0.1 * SR);
        for _ in 0..4 {
            let p = dj.pos;
            assert!(p < last, "逆向きに進んでいない");
            last = p;
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
        }
        // 1 秒かけて 5 秒進める (上限 4 倍速なので遅れて追いつく)
        drag(&mut dj, &mut pcm, 5.0 / 30.0 * SR, 30);
        // 1 秒止める: 目標に追いついて無音になる
        drag(&mut dj, &mut pcm, 0.0, 30);
        let target = p0 - 3.1 * SR + 5.0 * SR;
        assert!((dj.pos - target).abs() < 1.0, "{} {target}", dj.pos);
        let still = &pcm[pcm.len() - 2 * 9600..];
        assert!(rms(still) < 1e-4, "止めているのに鳴っている {}", rms(still));
        // 長くつかんだままでも無音で止まったまま
        drag(&mut dj, &mut pcm, 0.0, 300);
        assert!((dj.pos - target).abs() < 1.0);
        assert!(rms(&pcm[pcm.len() - 2 * 48_000..]) < 1e-5);
        // 離すと 1 倍速に戻り、つかみが外れる
        dj.release();
        drag(&mut dj, &mut pcm, 0.0, 15);
        assert!(!dj.scrubbing());
        let p = dj.pos;
        drag(&mut dj, &mut pcm, 0.0, 1);
        // (伸縮の倍率は次の曲へゆっくり寄せている分だけ 1 からずれている)
        assert!((dj.pos - p - 1600.0 * dj.stretch).abs() < 0.05);
        // 離してからの遅れは 1 倍速への立ち上がりの分 (約 SCRUB_RELEASE 秒) だけ
        let lag = target + 16.0 * 1600.0 - dj.pos;
        assert!((0.0..0.1 * SR).contains(&lag), "{lag}");
        let s = pcm_stats(&pcm);
        let src = pcm_stats(&a.pcm).click;
        assert_eq!(s.non_finite, 0);
        assert!(s.peak <= CEILING);
        assert!(s.click <= src, "クリック {} (元の曲 {src})", s.click);
    }

    /// つかんで大きく動かし、すぐ (50 / 100 / 200 ms) 離す: 追従が追いついていなくても、離した瞬間の目標位置
    /// (± 20 ms) から 1 倍速で再開する。継ぎ目にクリックが出ない
    #[test]
    fn quick_release_resumes_at_target() {
        let (a, _) = songs();
        let src = pcm_stats(&a.pcm).click;
        for ms in [50.0, 100.0, 200.0] {
            for dir in [1.0, -1.0] {
                let (mut dj, mut pcm) = grabbed();
                let target = dj.pos + dir * 1.5 * SR;
                // ドラッグ量は 30 Hz で届く。最後の移動量は離す直前に届く (UI と同じ順)
                let n = (ms * 48.0) as usize;
                let k = n.div_ceil(1600);
                let mut buf = vec![0f32; 2 * 1600];
                for i in 0..k {
                    dj.scrub_by(dir * 1.5 * SR / k as f64);
                    let m = (n - i * 1600).min(1600);
                    dj.process(&mut buf[..2 * m]);
                    pcm.extend_from_slice(&buf[..2 * m]);
                }
                dj.release();
                let mut after = 0.0;
                let mut buf = vec![0f32; 2 * 160];
                while dj.scrubbing() {
                    assert!(after < SR, "{ms} ms: 離した後に通常再生へ戻らない");
                    dj.process(&mut buf);
                    pcm.extend_from_slice(&buf);
                    after += 160.0;
                }
                let lag = target + after - dj.pos;
                assert!(
                    lag.abs() < 0.02 * SR,
                    "{ms} ms {dir}: ずれ {} ms",
                    lag / 48.0
                );
                let s = pcm_stats(&pcm);
                assert_eq!(s.non_finite, 0);
                assert!(
                    s.click <= src,
                    "{ms} ms {dir}: クリック {} (元の曲 {src})",
                    s.click
                );
            }
        }
    }

    /// 動かせるのは曲頭〜繋ぎの開始の少し手前まで。離すと予定どおり 8 小節境界から繋ぐ
    #[test]
    fn scrub_range_and_transition() {
        let (a, _) = songs();
        let (mut dj, mut pcm) = grabbed();
        drag(&mut dj, &mut pcm, -1e9, 60);
        assert!(dj.pos < 1.0, "{}", dj.pos);
        let plan = dj.plan.unwrap();
        assert_eq!(plan.kind, TransitionKind::LongMix);
        assert_eq!(plan.bar % 8, 0);
        drag(&mut dj, &mut pcm, 1e9, 30 * 60);
        let lim = dj.scrub_limit();
        assert_eq!(lim, plan.at - SCRUB_MARGIN * SR);
        assert!(dj.pos <= lim && dj.pos > lim - 1.0, "{} {lim}", dj.pos);
        assert!(dj.tr.is_none());
        // つかんでいる間は時間が進まないので、次の曲の締切もそのまま
        assert!((dj.secs_until_needed() - f64::INFINITY).abs() < 1.0 || dj.next.is_some());
        dj.release();
        let mut buf = vec![0f32; 2];
        while dj.tr.is_none() {
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
        }
        // 予定の小節頭ちょうどから始まる
        let t = dj.tr.as_ref().unwrap();
        assert_eq!(t.a0, a.bar_beat(plan.bar));
        assert!(t.x * 60.0 * SR / t.t0 < 2.0, "{}", t.x);
        let mut buf = vec![0f32; 2 * 4800];
        while dj.completed() == 0 {
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
        }
        let s = pcm_stats(&pcm);
        // A は次の曲へゆっくり寄せて伸縮している (skip_keeps_forced_kind と同じ 2% の余裕)
        assert!(s.click <= pcm_stats(&a.pcm).click * 1.02, "{}", s.click);
    }

    /// 一気に飛ぶ (Shift + クリック): 前後どちらへも、飛んだ先から 1 倍速で続く。上限より先は上限に収める。
    /// 継ぎ目にクリックが出ない。トランジション中・スキップの予定があるときは何もしない
    #[test]
    fn seek_to_jumps_with_crossfade() {
        let (a, b) = songs();
        let src = pcm_stats(&a.pcm).click;
        for to in [2.0 * SR, 20.0 * SR, 1e12] {
            let mut dj = Dj::new(5);
            dj.set_transition(Some(TransitionKind::LongMix));
            dj.push(a.clone());
            dj.seek(a.meta.bars[4] as f64);
            dj.push(b.clone());
            let mut pcm = vec![0f32; 2 * 24_000];
            dj.process(&mut pcm);
            let want = to.min(dj.scrub_limit());
            assert!(dj.seek_to(to, 0.0), "新しくつかんだ");
            assert!(dj.scrubbing());
            let mut after = 0.0;
            let mut buf = vec![0f32; 2 * 160];
            while dj.scrubbing() {
                assert!(after < 0.2 * SR, "通常再生へ戻らない");
                dj.process(&mut buf);
                pcm.extend_from_slice(&buf);
                after += 160.0;
            }
            // (最後のブロックの途中から伸縮の倍率で進むので、その分だけずれてよい)
            assert!(
                (want + after - dj.pos).abs() < 0.01 * SR,
                "{} {want}",
                dj.pos
            );
            // 通常再生 (伸縮込み) で続く
            let p = dj.pos;
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
            assert!((dj.pos - p - 160.0 * dj.stretch).abs() < 0.05);
            let s = pcm_stats(&pcm);
            assert_eq!(s.non_finite, 0);
            assert!(s.click <= src, "{to}: クリック {} (元の曲 {src})", s.click);
        }
        // スキップの予定があると飛ばない
        let (mut dj, _) = grabbed();
        dj.release();
        let mut buf = vec![0f32; 2 * 48_000];
        dj.process(&mut buf);
        dj.skip();
        let p = dj.pos;
        assert!(!dj.seek_to(0.0, 0.0) && !dj.scrubbing() && dj.pos == p);
    }

    /// トランジション中・スキップの予定があるときはつかめない。つかんでいる間はスキップを受けない
    #[test]
    fn scrub_refused_while_busy() {
        let (mut dj, _) = grabbed();
        dj.skip();
        assert!(!dj.skip);
        dj.release();
        let mut buf = vec![0f32; 2 * 48_000];
        dj.process(&mut buf);
        assert!(!dj.scrubbing());
        dj.skip();
        assert!(!dj.grab(0.0) && !dj.scrubbing());
        while dj.tr.is_none() {
            dj.process(&mut buf);
        }
        assert!(!dj.grab(0.0) && !dj.scrubbing());
        dj.scrub_by(-1e6);
        dj.release();
        assert!(dj.tr.is_some());
    }

    /// つかんで前後に動かしてから離しても、繋ぎの拍は揃う
    #[test]
    fn beats_line_up_after_scrub() {
        let (a, b) = (
            Score::from_yaml(NEON).unwrap(),
            Score::from_yaml(SUNSET).unwrap(),
        );
        let song = |s: &Score| {
            let meta = crate::render::Renderer::new(s).unwrap().meta().clone();
            Arc::new(Song::new(s.title.clone(), s.genre, meta, vec![]))
        };
        let kicks = crate::compose::kick_beats(&b);
        let prep = |dj: &mut Dj| {
            let mut pcm = vec![];
            assert!(dj.grab(0.0));
            drag(dj, &mut pcm, -0.13 * SR, 31);
            // 離すと目標位置へ飛ぶので、目標位置そのものを小数にする
            drag(dj, &mut pcm, 0.2101 * SR, 47);
            drag(dj, &mut pcm, 0.0, 10);
            dj.release();
            drag(dj, &mut pcm, 0.0, 30);
            assert!(!dj.scrubbing() && dj.tr.is_none());
            assert!(dj.pos.fract() != 0.0, "位置が小数になる場合を試す");
        };
        for (kind, lb) in variants() {
            let r = measure_alignment(song(&a), song(&b), &kicks, kind, lb, 0.0, &prep).unwrap();
            assert!(r.max_offset_ms < 1.5, "{r:?}");
            if kind.overlaps() {
                assert!(r.checked >= 16, "{r:?}");
            }
        }
    }

    /// 再生と同じ手順で n 曲を作曲して繋ぐ: 次の曲を作る前に繋ぎの区分を決め ([`Dj::next_link`])、
    /// 前の曲に合わせて (ジャンルの集合 `genres` から) 作曲し、種類を選ぶ。`legacy` なら区分を決めない (常に重ねる前提で
    /// 作曲し、種類は全種類から)。戻り値は各曲の (ジャンル, テンポ)、繋ぎごとの (種類, テンポ差,
    /// キーの差 (相対長調の主音の差の半音数 0〜11。テンポ差による音程のずれを含む。0 / 5 / 7 が同じキー・相対調・5 度関係))、
    /// 各曲の (主音のピッチクラス, 短調か)
    #[allow(clippy::type_complexity)]
    fn chain(
        n: usize,
        genres: &[Genre],
        forced: Option<TransitionKind>,
        seed: u64,
        legacy: bool,
    ) -> (
        Vec<(Genre, f64)>,
        Vec<(TransitionKind, f64, i32)>,
        Vec<(i32, bool)>,
    ) {
        use crate::compose::{After, endless};
        let mut next = endless(seed);
        let genres: Vec<GenreId> = genres.iter().map(|g| g.id()).collect();
        let mut dj = Dj::new(seed);
        dj.set_transition(forced);
        let (mut after, mut prev): (Option<After>, Option<Arc<Song>>) = (None, None);
        let (mut songs, mut pairs, mut keys) = (vec![], vec![], vec![]);
        for _ in 0..n {
            let link = if legacy {
                crate::compose::Link::Overlap
            } else {
                dj.next_link()
            };
            let s = next(
                &genres,
                after.clone().map(|a| After { link, ..a }).as_ref(),
                None,
            );
            let minor = s.key[0].scale.semis(2) == 3;
            keys.push((s.key[0].root.midi.rem_euclid(12), minor));
            // 相対長調の主音 (フリギアは +8 など。作曲側と同じ class_offset)
            let first =
                (s.key[0].root.midi + crate::compose::class_offset(s.key[0].scale)).rem_euclid(12);
            let diff = after.as_ref().map_or(0, |a| {
                let shift = (12.0 * (a.bpm / s.tempo[0].bpm).log2()).round() as i32;
                (first - a.key_class + shift).rem_euclid(12)
            });
            after = Some(After::of(&s));
            let r = crate::render::Renderer::new(&s).unwrap();
            let song = Arc::new(Song::new(s.title, s.genre, r.meta().clone(), vec![]));
            songs.push((Genre::of(s.genre).unwrap(), song.meta.bpm_at(0)));
            if let Some(a) = &prev {
                if legacy {
                    dj.class = None;
                }
                dj.pos = 0.0;
                let p = dj.choose(a, &song);
                dj.last_kind = Some(p.kind);
                dj.class = None;
                pairs.push((p.kind, song.meta.bpm_at(0) - a.meta.bpm_at(0), diff));
            }
            prev = Some(song);
        }
        (songs, pairs, keys)
    }

    /// 主音のピッチクラスごとの曲数 (C から) と、長調系 / 短調系が前の曲から切り替わった回数
    fn key_stats(keys: &[(i32, bool)]) -> ([usize; 12], usize) {
        let mut h = [0; 12];
        for k in keys {
            h[k.0 as usize] += 1;
        }
        (h, keys.windows(2).filter(|w| w[0].1 != w[1].1).count())
    }

    /// ジャンルの出現比率 ([`GENRES`] の順) と、同じジャンルが続く長さの平均・最大
    fn genre_stats(songs: &[(Genre, f64)]) -> ([f64; crate::compose::GENRES.len()], f64, usize) {
        use crate::compose::GENRES;
        let mut share = [0.0; GENRES.len()];
        for s in songs {
            share[GENRES.iter().position(|&g| g == s.0).unwrap()] += 1.0 / songs.len() as f64;
        }
        let runs: Vec<usize> = songs.chunk_by(|a, b| a.0 == b.0).map(|c| c.len()).collect();
        let mean = runs.iter().sum::<usize>() as f64 / runs.len() as f64;
        (share, mean, *runs.iter().max().unwrap())
    }

    /// 600 曲の連続再生 (全ジャンル。11 ジャンルでは 300 曲だと 1 ジャンル約 27 曲でばらつきが大きく、seed 11 の
    /// シンセウェーブが 14 曲 (一様の 0.52 倍) になった。seed 12〜14 は 300 曲でも通る): テンポは各ジャンルの範囲に収まり、範囲の中で散る (範囲の半分以上の値が出る)。
    /// 重ねる繋ぎの組はテンポ差 3 BPM 以内、ジャンルの比率はほぼ一様 (各 一様の 0.6〜1.4 倍。5 ジャンルのときの 12〜28% と同じ幅)。種類の分布は従来どおり
    /// (重なる種類 3.5〜5.5 割、どの種類も 27% 以下、同じ種類は続かない)。重ねない繋ぎではテンポが大きく変わる
    #[test]
    fn tempo_follows_genre() {
        use crate::compose::{GENRES, OVERLAP_STEP, bpm_range};
        use TransitionKind as K;
        let (songs, pairs, _) = chain(600, &[], None, 11, false);
        for g in GENRES {
            let (lo, hi) = bpm_range(g);
            let b: std::collections::BTreeSet<i64> = songs
                .iter()
                .filter(|s| s.0 == g)
                .map(|s| s.1 as i64)
                .collect();
            assert!(
                b.iter().all(|&x| (lo as i64..=hi as i64).contains(&x)),
                "{g:?} {b:?}"
            );
            assert!(b.len() as f64 > (hi - lo) / 2.0, "{g:?} {b:?}");
        }
        let (share, _, _) = genre_stats(&songs);
        let u = 1.0 / GENRES.len() as f64;
        assert!(
            share.iter().all(|s| (0.6 * u..=1.4 * u).contains(s)),
            "{share:?}"
        );
        let ov: Vec<f64> = pairs
            .iter()
            .filter(|p| p.0.overlaps())
            .map(|p| p.1.abs())
            .collect();
        // 近いテンポのジャンルが全部「直近 7 曲に 2 曲まで」の上限のときだけ、離れたジャンルへ伸縮で重ねる (まれ)
        let far = ov.iter().filter(|&&d| d > OVERLAP_STEP).count();
        assert!(far as f64 <= 0.03 * ov.len() as f64, "{far} {ov:?}");
        let kind_share =
            |k: K| pairs.iter().filter(|p| p.0 == k).count() as f64 / pairs.len() as f64;
        let overlap = ov.len() as f64 / pairs.len() as f64;
        assert!((0.35..=0.55).contains(&overlap), "{overlap}");
        assert!(
            K::ALL
                .iter()
                .all(|&k| (0.03..=0.27).contains(&kind_share(k)))
        );
        assert!(pairs.windows(2).all(|w| w[0].0 != w[1].0));
        assert!(pairs.iter().any(|p| !p.0.overlaps() && p.1.abs() >= 25.0));
    }

    /// テンポ域が重ならない 2 ジャンル (house + eurobeat) だけを選ぶと、ジャンルをまたぐ繋ぎは必ず重ねない種類になり、
    /// 重ねるのは同じジャンルが続くときだけ。比率は偏らない (各 35〜65%)。1 ジャンルだけでも重ねる繋ぎは選ばれる
    #[test]
    fn disjoint_genres_never_overlap_across() {
        let (songs, pairs, _) = chain(300, &[Genre::House, Genre::Eurobeat], None, 5, false);
        for (w, p) in songs.windows(2).zip(&pairs) {
            assert!(w[0].0 == w[1].0 || !p.0.overlaps(), "{w:?} {p:?}");
        }
        let (share, _, _) = genre_stats(&songs);
        let house = crate::compose::GENRES
            .iter()
            .position(|&g| g == Genre::House)
            .unwrap();
        assert!((0.35..=0.65).contains(&share[house]), "{share:?}");
        assert!(pairs.iter().filter(|p| p.0.overlaps()).count() >= 75);
        let (songs, pairs, _) = chain(30, &[Genre::Trance], None, 5, false);
        assert!(songs.iter().all(|s| s.0 == Genre::Trance));
        assert!(pairs.iter().any(|p| p.0.overlaps()));
    }

    /// 200 曲の連続再生: 重ねない繋ぎではキーも大きく変わる (前の曲とのキーの差が 12 通りのうち 10 通り以上、
    /// 主音は 12 音とも 5 曲以上)。重ねる繋ぎの組は同じキー・相対調か 5 度関係のまま
    #[test]
    fn keys_spread_with_cut_transitions() {
        let (_, pairs, keys) = chain(200, &[], None, 11, false);
        let (roots, _) = key_stats(&keys);
        assert!(roots.iter().all(|&n| n >= 5), "{roots:?}");
        let (ov, cut): (Vec<&(TransitionKind, f64, i32)>, Vec<_>) =
            pairs.iter().partition(|p| p.0.overlaps());
        assert!(ov.iter().all(|p| matches!(p.2, 0 | 5 | 7)), "{ov:?}");
        let diffs: std::collections::BTreeSet<i32> = cut.iter().map(|p| p.2).collect();
        assert!(diffs.len() >= 10, "{diffs:?}");
    }

    /// 重ねない前提で作った曲へは、作曲の後に重ねる種類へ固定し直しても重ねない (近い種類にして「… の代わり」)。
    /// 固定は次の曲の作曲から効く
    #[test]
    fn forced_overlap_respects_composed_link() {
        use TransitionKind as K;
        for (class, want) in [
            (Some(Link::Clean), K::ReverbOut),
            (Some(Link::Tail), K::ReverbOut),
            (Some(Link::Overlap), K::LongMix),
            (None, K::LongMix),
        ] {
            let mut dj = Dj::new(1);
            dj.push(dummy(140.0, 64));
            dj.push(dummy(141.0, 64));
            dj.class = class;
            dj.set_transition(Some(K::LongMix));
            let (a, b) = (dj.cur.clone().unwrap(), dj.next.clone().unwrap());
            let p = dj.choose(&a, &b);
            assert_eq!(p.kind, want, "{class:?}");
            assert_eq!(p.wanted, (want != K::LongMix).then_some(K::LongMix));
            assert_eq!(dj.next_link(), Link::Overlap);
        }
    }

    /// 種類を固定したとき: 重ねる種類に固定ならテンポ差は小さく、その種類のまま。重ねない種類に固定なら
    /// テンポを大きく変えてよい
    #[test]
    fn forced_kind_sets_tempo_class() {
        use TransitionKind as K;
        for k in [K::LongMix, K::FilterSweep] {
            let (_, pairs, _) = chain(40, &[], Some(k), 3, false);
            assert!(
                pairs
                    .iter()
                    .all(|p| p.0 == k && p.1.abs() <= 4.0 && matches!(p.2, 0 | 5 | 7)),
                "{pairs:?}"
            );
        }
        let (songs, pairs, _) = chain(90, &[], Some(K::Cut), 3, false);
        let diffs: std::collections::BTreeSet<i32> = pairs.iter().map(|p| p.2).collect();
        assert!(diffs.len() >= 10, "{diffs:?}");
        assert!(pairs.iter().all(|p| p.0 == K::Cut));
        assert!(
            pairs.iter().filter(|p| p.1.abs() >= 5.0).count() >= 6,
            "{pairs:?}"
        );
        assert!(pairs.iter().any(|p| p.1.abs() >= 20.0), "{songs:?}");
    }

    /// `cargo test --release -- --ignored --nocapture tempo_report` で連続再生のテンポ・ジャンル・繋ぎの分布を出す
    /// (docs/metrics.md)。曲数は TEMPO_SONGS (既定 300)
    #[test]
    #[ignore]
    fn tempo_report() {
        use crate::compose::{GENRES, bpm_range};
        use std::collections::BTreeMap;
        let n = std::env::var("TEMPO_SONGS").map_or(300, |v| v.parse().unwrap());
        let (h, e) = (Genre::House, Genre::Eurobeat);
        for (label, genres, forced) in [
            ("全ジャンル 自動", vec![], None),
            (
                "全ジャンル long_mix 固定",
                vec![],
                Some(TransitionKind::LongMix),
            ),
            ("全ジャンル cut 固定", vec![], Some(TransitionKind::Cut)),
            ("house のみ", vec![h], None),
            ("house + edm (重なる)", vec![h, Genre::Edm], None),
            ("house + eurobeat (重ならない)", vec![h, e], None),
        ] {
            let (songs, pairs, _) = chain(n, &genres, forced, 11, false);
            eprintln!("## {label} ({n} 曲)");
            for g in GENRES {
                let b: Vec<f64> = songs.iter().filter(|s| s.0 == g).map(|s| s.1).collect();
                if b.is_empty() {
                    continue;
                }
                let (lo, hi) = bpm_range(g);
                let mut hist = vec![0; (hi - lo) as usize + 1];
                let top = hist.len() - 1;
                for x in &b {
                    hist[((x - lo).round() as usize).min(top)] += 1;
                }
                let mean = b.iter().sum::<f64>() / b.len() as f64;
                eprintln!(
                    "{g:?}: {} 曲 平均 {mean:.1} 範囲 {lo}..{hi} の 1 BPM ごと {hist:?}",
                    b.len()
                );
            }
            let (share, mean_run, max_run) = genre_stats(&songs);
            let mut runs = [0; 8];
            for c in songs.chunk_by(|a, b| a.0 == b.0) {
                runs[c.len().min(8) - 1] += 1;
            }
            eprintln!(
                "比率 {:?} 続く長さ 平均 {mean_run:.2} 最大 {max_run} 1..8+ {runs:?}",
                share.map(|x| (x * 1000.0).round() / 10.0)
            );
            let mut by: BTreeMap<&str, [usize; 7]> = BTreeMap::new();
            for (w, p) in songs.windows(2).zip(&pairs) {
                let near = |g: Genre| {
                    let (lo, hi) = bpm_range(g);
                    w[0].1 >= lo - 3.0 && w[0].1 <= hi + 3.0
                };
                let key = if w[0].0 == w[1].0 {
                    "同ジャンル"
                } else if near(w[1].0) {
                    "別ジャンル (テンポ域が近い)"
                } else {
                    "別ジャンル (テンポ域が遠い)"
                };
                let i = TransitionKind::ALL.iter().position(|&k| k == p.0).unwrap();
                by.entry("全体").or_default()[i] += 1;
                by.entry(key).or_default()[i] += 1;
            }
            for (k, c) in &by {
                eprintln!("種類 {k} (cut long filter echo reverb scratch roll) {c:?}");
            }
            let mut d = [0; 5];
            for p in pairs.iter().filter(|p| p.0.overlaps()) {
                d[(p.1.abs().round() as usize).min(4)] += 1;
            }
            let far = pairs
                .iter()
                .filter(|p| !p.0.overlaps())
                .map(|p| p.1.abs())
                .fold(0.0, f64::max);
            eprintln!("重ねる組のテンポ差 0/1/2/3/4+ {d:?} 重ねない組の最大差 {far}");
        }
    }

    /// セクションを指定したダミー曲 ((種類, 開始小節 (1 始まり), 小節数))
    fn sectioned(bpm: f64, secs: &[(crate::score::SectionKind, u32, u32)]) -> Arc<Song> {
        let d = dummy(
            bpm,
            secs.iter().map(|s| (s.1 + s.2 - 1) as usize).max().unwrap(),
        );
        let mut meta = d.meta.clone();
        meta.sections = secs
            .iter()
            .map(|&(kind, bar, bars)| SectionMark {
                kind,
                name: String::new(),
                bar,
                bars,
                start: meta.bars[bar as usize - 1],
                end: meta.bars[(bar + bars - 1) as usize],
            })
            .collect();
        Arc::new(Song::new(d.title.clone(), Genre::House.id(), meta, vec![]))
    }

    /// セットアップ (8 小節) のある曲: ミックスインはセットアップの頭、切る種類はセットアップを飛ばしてその次から入る。
    /// ロングミックスは B のセットアップ + イントロの長さまで (イントロが無ければ 8 小節、8 小節以上あれば 16 小節)
    #[test]
    fn setup_entry_and_long_mix_length() {
        use crate::score::SectionKind as S;
        use TransitionKind as K;
        let a = sectioned(
            140.0,
            &[(S::Setup, 1, 8), (S::Drop, 9, 48), (S::Outro, 57, 8)],
        );
        let with_intro = sectioned(
            140.0,
            &[
                (S::Setup, 1, 8),
                (S::Intro, 9, 8),
                (S::Drop, 17, 40),
                (S::Outro, 57, 8),
            ],
        );
        let no_intro = sectioned(
            140.0,
            &[(S::Setup, 1, 8), (S::Drop, 9, 48), (S::Outro, 57, 8)],
        );
        for (b, len) in [(with_intro, 16), (no_intro.clone(), 8)] {
            assert_eq!(b.mix_in_bar(), 0);
            assert_eq!(b.mix_in_len(), len);
            for k in [K::LongMix, K::FilterSweep, K::EchoOut, K::ReverbOut] {
                assert_eq!(b.entry_bar(k), 0, "{k:?}");
            }
            for k in [K::Cut, K::Scratch, K::Roll] {
                assert_eq!(b.entry_bar(k), 8, "{k:?}");
            }
            let mut dj = Dj::new(1);
            dj.push(a.clone());
            dj.push(b.clone());
            dj.set_transition(Some(K::LongMix));
            let (x, y) = (dj.cur.clone().unwrap(), dj.next.clone().unwrap());
            let p = dj.choose(&x, &y);
            assert_eq!((p.kind, p.len, p.bar % 8), (K::LongMix, len, 0));
            assert!(p.bar + p.len <= x.bars());
        }
    }

    /// roll は A のミックスアウト位置 (アウトロ = 次のセクションの頭) から L 小節をループして詰め、全体 2L 小節。
    /// B は 9 小節目の 2L 小節前 (セットアップの途中) から無音で走らせた位置にいて、ロールの終わりにイントロ
    /// (サビ頭の曲はドロップ) の頭 = 9 小節目の頭から入る。テンポが違っても (切る種類はテンポ自由) 同じ
    #[test]
    fn roll_from_section_head_until_b_entry() {
        use crate::score::SectionKind as S;
        use TransitionKind as K;
        let a = sectioned(
            140.0,
            &[(S::Setup, 1, 8), (S::Drop, 9, 48), (S::Outro, 57, 8)],
        );
        let with_intro = sectioned(
            140.0,
            &[
                (S::Setup, 1, 8),
                (S::Intro, 9, 8),
                (S::Drop, 17, 40),
                (S::Outro, 57, 8),
            ],
        );
        let drop_head = sectioned(
            150.0,
            &[(S::Setup, 1, 8), (S::Drop, 9, 48), (S::Outro, 57, 8)],
        );
        for b in [with_intro, drop_head] {
            for l in [1usize, 2, 4] {
                let mut dj = Dj::new(1);
                dj.loop_bars = Some(l);
                dj.set_transition(Some(K::Roll));
                dj.push(a.clone());
                dj.seek(a.meta.bars[a.mix_out_bar() - 2] as f64);
                dj.push(b.clone());
                let (out, bar) = (a.mix_out_bar(), a.meta.bars.clone());
                let mut buf = [0f32; 256];
                let (mut lo, mut hi, mut started) = (f64::MAX, 0f64, false);
                while dj.completed() == 0 {
                    dj.process(&mut buf);
                    let Some(t) = &dj.tr else { continue };
                    if !started {
                        started = true;
                        assert_eq!((t.loop_bars, t.a0), (l, a.bar_beat(out)), "{l}");
                        // ロール全体は 2L 小節、B は 9 小節目の 2L 小節前にいる (波形表示)
                        assert!((t.enter - 2.0 * l as f64 * t.bl).abs() < 1e-9, "{l}");
                        let vb = dj.view()[1].clone().unwrap();
                        let want = b.frame_at_beat(b.bar_beat(8 - 2 * l));
                        assert!((vb.frame - want).abs() < 300.0, "{l}: {} {want}", vb.frame);
                    }
                    if !t.entered {
                        // A は開始小節から L 小節の中だけを読む
                        lo = lo.min(t.fa);
                        hi = hi.max(t.fa);
                    } else if t.fb < b.meta.bars[9] as f64 {
                        // B は 9 小節目の頭から
                        assert!(t.fb >= b.meta.bars[8] as f64 - 1.0, "{l}");
                    }
                }
                let (s, e) = (bar[out] as f64, bar[out + l] as f64);
                assert!(
                    lo >= s - 1.0 && hi <= e && hi > e - 2000.0,
                    "{l}: {lo} {hi}"
                );
            }
        }
    }

    // -----------------------------------------------------------------------
    // 音程を保ったテンポの変更 (伸縮)
    // -----------------------------------------------------------------------

    /// a → b を `mode` で、A の `from` 小節目から繋ぎ終えて B の `after` 秒後まで回す。
    /// (出力, 出力フレームごとの cur / A の伸縮の倍率)
    fn run_mode(
        a: &Arc<Song>,
        b: &Arc<Song>,
        kind: TransitionKind,
        mode: TempoMode,
        from: usize,
        after: f64,
    ) -> (Vec<f32>, Vec<f64>, TransitionRecord) {
        let mut dj = Dj::new(3);
        dj.tempo = mode;
        dj.set_transition(Some(kind));
        dj.push(a.clone());
        dj.seek(a.meta.bars[from] as f64);
        dj.push(b.clone());
        let (mut pcm, mut ratio, mut buf) = (vec![], vec![], [0f32; 2]);
        let mut tail = 0.0;
        while tail < after * SR {
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
            ratio.push(match &dj.tr {
                Some(t) => t.sa,
                None => dj.stretch,
            });
            if dj.completed() > 0 {
                tail += 1.0;
            }
        }
        (pcm, ratio, dj.last_transition().unwrap())
    }

    /// 倍率が 1 のままなら (同じテンポの曲へ繋ぐ) 伸縮しない場合とビット一致する (繋ぎを含めて)
    #[test]
    fn stretch_unity_mixer_is_bit_exact() {
        // sunset_drive はテンポが一定 (132 bpm)
        let (_, a) = songs();
        for kind in [
            TransitionKind::Cut,
            TransitionKind::LongMix,
            TransitionKind::Roll,
        ] {
            let from = a.mix_out_bar() - 10;
            let (x, r, _) = run_mode(a, a, kind, TempoMode::Auto, from, 2.0);
            let (y, _, _) = run_mode(a, a, kind, TempoMode::Off, from, 2.0);
            assert!(r.iter().all(|&s| s == 1.0));
            assert!(x == y, "{kind}");
        }
    }

    /// 次の曲へゆっくり寄せる: 1 小節あたり 0.1% 以下で歩み寄りの倍率 (B のテンポとの差の半分) へ近づき、行き過ぎない。
    /// 差が 10% を超えても ±5% で止まる
    #[test]
    fn stretch_drifts_toward_next_song() {
        for (tb, want) in [
            (132.0, (132.0f64 / 128.0).sqrt()),
            (150.0, 1.0 + MAX_DJ_STRETCH),
        ] {
            let (a, b) = (dummy(128.0, 96), dummy(tb, 64));
            let mut dj = Dj::new(1);
            dj.push(a.clone());
            dj.push(b.clone());
            let bar = 4 * (60.0 * SR / 128.0).round() as usize;
            let mut buf = vec![0f32; 2 * bar];
            let mut last = 1.0;
            for i in 0..80 {
                dj.process(&mut buf);
                if dj.tr.is_some() {
                    break;
                }
                let d = dj.stretch - last;
                // 1 小節あたりの変化は 0.1% (曲の小節あたり。出力の小節では寄せた分だけわずかに多い)
                assert!(
                    (0.0..=DRIFT_PER_BAR * dj.stretch * 1.0001).contains(&d),
                    "{i}: {d}"
                );
                assert!(dj.stretch <= want + 1e-12);
                if i == 9 {
                    assert!((dj.stretch - 1.01).abs() < 0.0005, "{}", dj.stretch);
                }
                last = dj.stretch;
            }
            // 寄せ切った (B が 3% 差なら半分の 1.5% へ約 16 小節で届く)
            assert!((last - want).abs() < 1e-9, "{tb}: {last}");
        }
    }

    /// 歩み寄り (全種類): A はゆっくり寄せて差のほぼ半分を受け持ち、B は A の実テンポに合わせて (残りの半分を受け持って)
    /// 入り、繋ぎの後は 1 小節あたり 0.1% で本来のテンポへ戻る。倍率はデッキごとに跳ねない。
    /// A が寄せ切れていない (開始の直前に届いた) ときは開始の 2 小節前から 1 小節 2% で寄せ、残りを B が受け持つ。
    /// 差が ±5% ずつで埋まらなければ両方 5% で止まり、残りは切り替えで変わる
    #[test]
    fn cut_approach_meets_halfway() {
        use TransitionKind as K;
        let (ta, tb) = (128.0, 134.0);
        let g: f64 = tb / ta;
        let bar_b = 4.0 * 60.0 * SR / tb;
        for kind in K::ALL {
            let (a, b) = (dummy(ta, 64), dummy(tb, 64));
            // 戻り切るまで (約 23 小節) 流す
            let (_, ratio, rec) = run_mode(&a, &b, kind, TempoMode::Auto, 0, 26.0 * bar_b / SR);
            let (sa, sb) = rec.stretch;
            // A と B が差をほぼ半分ずつ受け持つ (A は寄せ切っている)
            assert!((sa - g.sqrt()).abs() < 1e-9, "{kind}: A {sa}");
            assert!((tb * sb - ta * sa).abs() < 1e-6, "{kind}: B {sb}");
            assert!((sa.ln() + sb.ln()).abs() < 1e-9, "{kind}: {sa} {sb}");
            // 倍率はデッキごとに連続 (A は 1 小節 0.1% 以下、繋ぎの間は一定、B は 1 小節 0.1% 以下で 1 へ戻る)
            let end = rec.end as usize + 1;
            let step = |w: &[f64]| (w[1] - w[0]).abs();
            assert!(
                ratio[..end - 1].windows(2).map(step).fold(0.0, f64::max)
                    <= DRIFT_PER_BAR * 1.06 / (4.0 * 60.0 * SR / ta),
                "{kind}"
            );
            let after = &ratio[end..];
            assert!((after[0] - sb).abs() < 1e-6, "{kind}: {}", after[0]);
            assert!(
                after
                    .windows(2)
                    .all(|w| w[1] >= w[0] && step(w) <= DRIFT_PER_BAR / bar_b)
            );
            assert_eq!(*after.last().unwrap(), 1.0, "{kind}: 戻り切っていない");
        }
        // 開始の直前に届いた: A は 1 小節で 2% 寄せ (半分の 2.3% に届かない)、残りを B が受け持つ
        let (a, b) = (dummy(ta, 64), dummy(tb, 64));
        let (_, ratio, rec) = run_mode(&a, &b, K::Cut, TempoMode::Auto, a.mix_out_bar() - 1, 0.1);
        let (sa, sb) = rec.stretch;
        assert!((sa - 1.02).abs() < 1e-3, "A {sa}");
        assert!((tb * sb - ta * sa).abs() < 1e-6, "B {sb}");
        let max_step = ratio[..rec.start as usize]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(
            max_step <= RAMP_PER_BAR * 1.03 / (4.0 * 60.0 * SR / ta),
            "{max_step}"
        );
        // 差が大きい (140 → 100) と、A −5%・B +5% で止まり、残りは切り替えで変わる
        let (a, b) = (dummy(140.0, 64), dummy(100.0, 64));
        let (_, _, rec) = run_mode(&a, &b, K::Cut, TempoMode::Auto, 0, 0.1);
        assert_eq!(rec.stretch, (1.0 - MAX_DJ_STRETCH, 1.0 + MAX_DJ_STRETCH));
        // 伸縮しない設定では何もしない
        let (_, _, rec) = run_mode(&a, &b, K::Cut, TempoMode::Off, 40, 0.1);
        assert_eq!(rec.stretch, (1.0, 1.0));
    }

    /// 繋ぎが続く: B が本来のテンポへ戻り切る前に次の曲 C が届くと、今の倍率からそのまま C への歩み寄りに入る
    /// (倍率は跳ねず、1 小節あたり 0.1% 以下で動く)
    #[test]
    fn stretch_chains_without_jumps() {
        let (a, b, c) = (dummy(128.0, 64), dummy(134.0, 64), dummy(126.0, 64));
        let mut dj = Dj::new(5);
        dj.set_transition(Some(TransitionKind::LongMix));
        dj.push(a.clone());
        dj.push(b.clone());
        let mut buf = [0f32; 2];
        let bar_b = 4.0 * 60.0 * SR / 134.0;
        let (mut prev, mut track, mut pushed_at) = (None::<f64>, vec![], None);
        while dj.completed() < 2 {
            dj.process(&mut buf);
            if dj.completed() == 1 && dj.tr.is_none() {
                let s = dj.stretch;
                if let Some(p) = prev {
                    assert!((s - p).abs() <= DRIFT_PER_BAR * 1.06 / bar_b, "{p} → {s}");
                }
                prev = Some(s);
                track.push(s);
                // 繋ぎの 4 小節後に C が届く (B はまだ戻り切っていない)
                if pushed_at.is_none() && track.len() as f64 > 4.0 * bar_b {
                    assert!(s < 0.985, "{s}");
                    dj.push(c.clone());
                    pushed_at = Some(track.len());
                }
            }
        }
        let k = pushed_at.unwrap();
        // 届くまでは 1 へ戻り、届いた後は C との中間 (126 / 134 の平方根) へ寄せる
        assert!(track[k - 1] > track[0]);
        let want = (126.0f64 / 134.0).sqrt();
        assert!(
            (track.last().unwrap() - want).abs() < 1e-9,
            "{}",
            track.last().unwrap()
        );
    }

    /// A・B をそれぞれ伸縮 (±5% まで) で寄せた後の差が 0.25 BPM 以内なら重ねる繋ぎにでき、超えれば重ねない
    /// (120 → 132.8 は A 126・B 126.16 で差 0.16、133.2 は 126.54 で 0.54)。伸縮しない設定では今までどおり差 8% まで
    /// 可変速で重ねる。残りの差は可変速で寄せるので、重ねても拍はずれない (拍ずれの最大 0.1 ms 未満)。
    /// B は −5% で入り、終わった後は 1 小節あたり 0.1% で元のテンポへ戻る
    #[test]
    fn drift_widens_overlap() {
        use TransitionKind as K;
        let a = dummy(120.0, 64);
        let kicks: Vec<f64> = (0..256).map(|i| i as f64).collect();
        let plan = |tb, mode| {
            let mut dj = Dj::new(1);
            dj.tempo = mode;
            dj.push(a.clone());
            dj.push(dummy(tb, 64));
            dj.set_transition(Some(K::LongMix));
            let (x, y) = (dj.cur.clone().unwrap(), dj.next.clone().unwrap());
            dj.choose(&x, &y)
        };
        // 差 10.7% は半々では片側 5.2% になるので、A・B とも ±5% まで寄せる
        let p = plan(132.8, TempoMode::Auto);
        assert_eq!((p.kind, p.drift), (K::LongMix, 1.0 + MAX_DJ_STRETCH));
        assert!(!plan(133.2, TempoMode::Auto).kind.overlaps());
        assert_eq!(plan(126.4, TempoMode::Off).kind, K::LongMix);
        assert_eq!(plan(132.8, TempoMode::Off).kind, K::ReverbOut);
        for kind in [K::LongMix, K::FilterSweep] {
            let r = measure_alignment(
                a.clone(),
                dummy(132.8, 64),
                &kicks,
                kind,
                None,
                0.0,
                &|dj| dj.seek(0.0),
            )
            .unwrap();
            assert!(r.max_offset_ms < 0.1 && r.checked >= 16, "{kind}: {r:?}");
        }
        // 倍率: A は +5%、B は −5% で入り、終わった後はゆっくり 1 へ戻る
        let (_, ratio, rec) = run_mode(&a, &dummy(132.8, 64), K::LongMix, TempoMode::Auto, 0, 8.0);
        assert!((rec.stretch.0 - 1.05).abs() < 1e-9, "{:?}", rec.stretch);
        assert!((rec.stretch.1 - 0.95).abs() < 1e-9, "{:?}", rec.stretch);
        let after = &ratio[rec.end as usize + 1..];
        assert!(after.windows(2).all(|w| w[1] >= w[0] && w[1] <= 1.0));
        let last = *after.last().unwrap();
        assert!(last > 0.95 && last < 0.96, "{last}");
    }

    /// 伸縮中もトランジションの拍は揃う (全種類。A は固定の倍率 0.95 / 1.05)
    #[test]
    fn beats_line_up_while_stretched() {
        let (a, b) = (
            Score::from_yaml(NEON).unwrap(),
            Score::from_yaml(SUNSET).unwrap(),
        );
        let song = |s: &Score| {
            let meta = crate::render::Renderer::new(s).unwrap().meta().clone();
            Arc::new(Song::new(String::new(), s.genre, meta, vec![]))
        };
        let kicks = crate::compose::kick_beats(&b);
        for r in [0.95, 1.05] {
            for (kind, lb) in variants() {
                let al = measure_alignment(song(&a), song(&b), &kicks, kind, lb, 0.0, &|dj| {
                    dj.tempo = TempoMode::Fixed(r)
                })
                .unwrap();
                assert!(al.max_offset_ms < 1.5, "x{r} {al:?}");
            }
        }
    }

    /// 登録簿の全種類と移行前の種類が求めるデッキのエフェクトを作れる (名前・パラメータがエフェクトの登録簿にある)
    #[test]
    fn fx_requests_resolve() {
        let ctx = Ctx {
            sr: SR as f32,
            spb: 24000.0,
            beat: 0.0,
            frame: 0,
        };
        for k in TransitionKind::ALL {
            let d = k.def();
            for r in d.filters().into_iter().flatten().chain(d.send()) {
                let kind = crate::fx::registry().effect(r.kind).unwrap();
                for (n, _) in r.params {
                    assert!(
                        kind.params().iter().any(|p| p.name == *n),
                        "{} {n}",
                        d.name()
                    );
                }
                new_fx(&r, &ctx);
            }
        }
    }

    // ---- 一時テスト (段 6 の間だけ置く): 新旧のビット比較 (baseline の mix が通らない分岐) ----
    fn golden_hash(h: &mut u64, x: &[u8]) {
        for &b in x {
            *h = (*h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }

    fn golden_pcm(pcm: &[f32]) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325;
        for v in pcm {
            golden_hash(&mut h, &v.to_bits().to_le_bytes());
        }
        h
    }

    /// 曲を流しきって、PCM のハッシュ・記録・表示を返す
    fn golden_run(dj: &mut Dj, secs: f64, late: Option<(f64, Arc<Song>)>) -> String {
        let mut buf = vec![0f32; 512];
        let mut pcm = vec![];
        let mut out = String::new();
        let mut late = late;
        let n = (secs * 48000.0 / 256.0) as usize;
        for i in 0..n {
            if let Some((t, _)) = &late
                && i as f64 * 256.0 / 48000.0 >= *t
            {
                dj.push(late.take().unwrap().1);
            }
            if i % 64 == 0 {
                out += &format!(
                    "{:?} {:?} {:?}|",
                    dj.transition_info(),
                    dj.view()
                        .map(|v| v.map(|v| (v.frame, v.speed, v.jumpy, v.cues))),
                    dj.speeds()
                );
            }
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
        }
        format!(
            "{:x} {:?} {} {out}",
            golden_pcm(&pcm),
            dj.last_transition(),
            dj.completed()
        )
    }

    #[test]
    #[ignore]
    fn stage6_golden() {
        let path = std::env::var("IBGM_DJ_GOLDEN").expect("IBGM_DJ_GOLDEN");
        let mut lines: Vec<String> = vec![];
        // 1. 計画: テンポの組・曲の長さ・固定・スキップ・区分・ループ長・seed
        let pairs = [
            (128.0, 132.0),
            (140.0, 100.0),
            (140.0, 72.0),
            (128.0, 128.2),
            (120.0, 126.0),
            (150.0, 75.0),
            (174.0, 140.0),
            (126.0, 128.0),
        ];
        let mut kinds: Vec<Option<TransitionKind>> = vec![None];
        kinds.extend(TransitionKind::ALL.map(Some));
        for &(ta, tb) in &pairs {
            for &(na, nb) in &[(64, 64), (40, 24), (12, 9), (96, 48)] {
                for &k in &kinds {
                    for skip in [false, true] {
                        for class in [
                            None,
                            Some(Link::Overlap),
                            Some(Link::Tail),
                            Some(Link::Clean),
                        ] {
                            for lb in [None, Some(1), Some(4)] {
                                for tm in [TempoMode::Auto, TempoMode::Off] {
                                    let mut h = 0xcbf2_9ce4_8422_2325u64;
                                    for seed in 0..6 {
                                        let mut dj = Dj::new(seed);
                                        dj.tempo = tm;
                                        dj.loop_bars = lb;
                                        dj.push(dummy(ta, na));
                                        dj.seek((seed as f64) * 48000.0 * 7.0);
                                        dj.push(dummy(tb, nb));
                                        dj.set_transition(k);
                                        dj.class = class;
                                        if skip {
                                            dj.skip();
                                        }
                                        dj.last_kind =
                                            TransitionKind::ALL.get(seed as usize).copied();
                                        let (a, b) =
                                            (dj.cur.clone().unwrap(), dj.next.clone().unwrap());
                                        // 短い曲で開始位置が曲の外に出ると (変更前から) パニックする。それも結果として比べる
                                        let p = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| dj.choose(&a, &b)),
                                        );
                                        golden_hash(
                                            &mut h,
                                            format!("{:?} {:?}", p.ok(), dj.rng).as_bytes(),
                                        );
                                    }
                                    lines.push(format!(
                                        "plan {ta} {tb} {na} {nb} {k:?} {skip} {class:?} {lb:?} {tm:?} {h:x}"
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        // 2. 実際の曲: 固定の各種類 × 伸縮 (auto / off / fixed) × スキップの位置
        let (a, b) = songs();
        for &k in &kinds {
            for tm in [TempoMode::Auto, TempoMode::Off, TempoMode::Fixed(1.03)] {
                for at in [None, Some(12), Some(3)] {
                    let mut dj = Dj::new(9);
                    dj.tempo = tm;
                    dj.set_transition(k);
                    dj.push(a.clone());
                    dj.seek(a.meta.bars[a.mix_out_bar() - at.unwrap_or(10)] as f64);
                    dj.push(b.clone());
                    if at.is_some() {
                        dj.skip();
                    }
                    lines.push(format!(
                        "song {k:?} {tm:?} {at:?} {}",
                        golden_run(&mut dj, 50.0, None)
                    ));
                }
            }
        }
        // 3. 次の曲が遅れる: ループで待つ / ミックスアウトの直前に届く / スキップしてから届く
        for late in [0.5, 3.0, 9.0, 20.0] {
            for skip in [false, true] {
                for &k in &[
                    None,
                    Some(TransitionKind::LongMix),
                    Some(TransitionKind::EchoOut),
                ] {
                    let mut dj = Dj::new(4);
                    dj.set_transition(k);
                    dj.push(a.clone());
                    dj.seek(a.meta.bars[a.mix_out_bar() - 2] as f64);
                    if skip {
                        dj.skip();
                    }
                    lines.push(format!(
                        "late {late} {skip} {k:?} {}",
                        golden_run(&mut dj, 50.0, Some((late, b.clone())))
                    ));
                }
            }
        }
        // 4. 自動選択の連鎖 (区分を作曲前に決める流れ)
        for seed in 0..12 {
            let mut dj = Dj::new(seed);
            let mut out = String::new();
            dj.push(a.clone());
            for i in 0..6 {
                let _ = dj.next_link();
                dj.push(if i % 2 == 0 { b.clone() } else { a.clone() });
                if let Some(cur) = dj.cur.clone() {
                    dj.seek(cur.meta.bars[cur.mix_out_bar().saturating_sub(9)] as f64);
                }
                out += &golden_run(&mut dj, 40.0, None);
            }
            lines.push(format!(
                "chain {seed} {:x}",
                golden_pcm(&[]) ^ {
                    let mut h = 0u64;
                    golden_hash(&mut h, out.as_bytes());
                    h
                }
            ));
        }
        let text = lines.join("\n");
        match std::fs::read_to_string(&path) {
            Ok(old) => {
                let bad: Vec<_> = old
                    .lines()
                    .zip(text.lines())
                    .filter(|(o, n)| o != n)
                    .take(3)
                    .collect();
                assert!(
                    bad.is_empty() && old.lines().count() == text.lines().count(),
                    "{bad:#?}"
                );
                eprintln!("一致: {} 行", lines.len());
            }
            Err(_) => {
                std::fs::write(&path, &text).unwrap();
                eprintln!("書き出し: {} 行", lines.len());
            }
        }
    }
}
