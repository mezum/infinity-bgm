# 空間系の FX と「隙間を埋める」効果音の調査と案 (2026-12-16)

ユーザーの要望「足りないシンセや音源を足して、既存の曲の隙間を埋めて 1 段質を上げたい」のうち、選ばれた 2 つ
**(A) 空間系の FX** と **(B) 隙間を埋める効果音 (FX トラック)** について、いまあるものの棚卸し・隙間の計測・外の定番・案をまとめる。
ブラス・生楽器風の音色は今回は対象外 (8 章で将来の候補として触れるだけ)。**この文書ではコードを変えていない。**

印: [事実] コードか計測で確かめた / [推測] 確かめていない見込み。

## 0. 結論

- **時間の隙間が一番大きい** [事実]: セクションの変わり目の前後 2 小節に FX が何も無い割合は、ドロップの頭・ブレイクの入りではほぼ 0% だが、
  **イントロ → ヴァース 72%、ヴァース → アウトロ 73%、ドロップ → ヴァース 57%、セットアップ → イントロ 53%、ドロップ → アウトロ 45%**。
  ジャンル別ではチップチューン 50%・フレンチハウス 42%・peak-time 41%・プログレッシブハウス 40%・アシッドテクノ 39% が多い。
  FX の型は rev_crash に偏る (デトロイト 52%・フレンチ 50%・ミニマル 50%・ピアノハウス 48%・アシッドハウス 48% が rev_crash)。
- **帯域の隙間はブレイクの高域** [事実]: ブレイクはエネルギーのほぼ全部が 250 Hz〜2 kHz (中央値 −1.0 dB) で、8 kHz 以上は
  中央値 −19 dB。メロディックダブステップ −38・peak-time −27・ハードテクノ −26・アシッドテクノ −25・デトロイト −23 dB と、空気感の帯域が空く。
- **空間の隙間はヴァース・イントロ・アウトロの狭さとアウトロの穴** [事実]: S/M (Side/Mid) はドロップ −7.9 dB に対し、ヴァース −12・
  イントロ −14・アウトロ −16 dB (中央値)。アシッドハウス・ミニマル・テックハウス・ピアノハウスのヴァースは −20 dB 前後。
  アウトロは 10 ms の枠でセクションの平均より 15 dB 以上小さい「穴」が中央値 6% (フレンチハウス 11%・ミニマル 9%)。
- **リバーブ・ディレイは数はあるが種類が 1 つずつ** [事実]: 1 曲に平均 6.6 本のリバーブ (Freeverb、モジュレーション無し) と 8.2 本の
  ディレイ (全部ピンポン) を、トラックごとの挿し込みで持つ。センド/バスは無い。ディレイのピンポン・帰還路のフィルタ、リバーブのプリディレイ・
  ローカット/ハイカットは**既にある** (要望の例のうち、この 2 つは足さなくてよい)。
- **推奨の順** (5 章): ① 作曲の側で、空いている境界に既存の FX と「ディレイ/リバーブのスロー」(オートメーションだけ) を置く →
  ② `reverb` に変調・ダッキング・フリーズの項目 (既定で出力不変) → ③ 新しい FX トラック `atmos` (ノイズ + フィルタ + 変調リバーブの床) を
  ブレイク・イントロ・アウトロに。シマー・グラニュラー・センド/バスはその後。

## 1. いまあるもの (棚卸し)

### 1.1 空間系・変調系のエフェクトのプラグイン (`plugins-src/builtin/*/src/lib.rs`) [事実]

| プラグイン | 項目 (既定値) | 作り・欠けているもの |
|---|---|---|
| `reverb` | size 0.7・damp 0.4・mix 0.25・width 1・predelay 0 (ms, 〜250)・lowcut 0・highcut 0・dry 1 | Freeverb (コム 8 + オールパス 4、左右で 23 サンプルずらす)。入力は L+R のモノ。帰還 = 0.7 + 0.28·size (size 0.9 で約 0.95 → 減衰 5 秒程度 [推測])。**変調なし・初期反射なし・フリーズなし・ダッキングなし**。長さは足りるが、変調が無いので長い尾が金属的になりやすい [推測] |
| `delay` | time 0.75 (拍)・feedback 0.4・mix 0.3・pingpong true・damp 0.3・lowcut 0 | テンポ同期のみ (最大 4 秒)。**ピンポン・帰還路のローパス (damp)・ハイパス (lowcut) はある**。テープ風の揺れ (wow)・帰還路の飽和・ダッキング・左右で別の時間 (例 1/8 と 3/16) は無い |
| `chorus` / `flanger` / `phaser` | rate・depth・delay/freq・mix・sync・phase (左右の位相差) | テンポ同期の LFO あり |
| `width` / `haas` / `autopan` / `tremolo` / `notepan` | 幅・片側の遅れ・周期 (拍)・深さ | 広げる道具は揃う。モノラル互換の上限 (モノラル化 −1.5 dB) が既にある (docs/sound_design.md「ステレオの広がり」) |
| `duck` | source・depth・release | 他のトラックのノート頭で下げる (サイドチェイン)。自分の入力 (dry) で wet を下げる道は無い |
| `filter` / `eq` / `crush` / `drive` / `hardclip` / `ringmod` / `brake` / `comp` | — | `brake` はテープストップ。ノイズの床・粒は作れない |

- **センド/バス: 無い** [事実]。`Track` は `fx: Vec<FxSpec>` の挿し込みだけ、`Master` にチェーンが 1 本 (`crates/core/src/score.rs`)。
  描画の `render_stems` の group はステムの書き出し用で、エフェクトの戻りではない。
- プラグインの境界: エフェクトは自分の入力 (l・r) と、任意でサイドチェイン 1 本を見られる。インスタンスごとにメモリ 64 MiB・1 回の呼び出し約 1 秒まで
  (docs/plugins.md 3.5)。長いリバーブ・グラニュラーのバッファ (数秒 × 2ch) は収まる。

### 1.2 変わり目の FX (`transition.rs`・`sound.rs::fx_tracks` と `riser`/`fall`) [事実]

| トラック | 音源 | 置き場所 |
|---|---|---|
| `rev_crash` / `rev_kick` / `rev_clap` | ドラムの逆再生 (swell で後半に立ち上がる) | ドロップの頭の前、ブレイク明け、重要度 1 の境界の 40%、ドロップ内の 8 小節目 |
| `uplift` | `Uplifter` (ノイズ + 2 オクターブ上昇) | ドロップの頭の 4 小節前 (40%、ジャンルの `uplift`) |
| `impact` / `subdrop` | `Impact` / `SubDrop` | ドロップの頭 (ジャンルの確率) |
| `downlift` | `Downlifter` | ブレイクの入り (60%)、アウトロの頭 (50%) |
| `riser` / `fall` | `Riser` / `Fall` (ノイズの掃引。riser はフェイザー → ディレイ → リバーブ) | ビルド・ブレイクの入り (ジャンルの骨組み側) |
| `orch` | プリセット `OrchHit` | ユーロビート・big room・トランス系の合いの手 |
| `chip_sweep` / `chip_fall` | LFSR ノイズ | チップチューン専用 |
| `chime_up` / `chime_down` | `WindChime` + リバーブ | ブレイクの頭・落ちサビ・ブリッジ |

- FX のトラックは「リバーブの本数を増やさない」方針でディレイの尾だけ (`tail`)。rev_crash は幅 1.5 だけ。
- **アトモス (床のノイズ・ドローン)・スイープの短い型・スロー (ディレイ/リバーブの瞬間的な増量) は無い**。シンセには `Noise` の波形があるので、
  作曲の側で「ノイズ + フィルタ + LFO + リバーブ」のトラックは今の部品で作れる [事実: `crates/core/src/synth.rs` の `Wave::Noise`]。

## 2. 隙間の計測

### 2.1 測り方 (コミットしていない一時的なテスト)

`crates/compose/src/compose/tests/reports/` に `#[ignore]` のテストを一時的に置き、全 29 ジャンル × seed 1〜4 (116 曲) を
`generate` → `crate::render` して、行をタブ区切りでファイルに書き、Python で集計した。seed 2〜4 は `scripts/heavy.sh` を通して 6 並列で約 20 分。
WAV は作っていない (PCM はメモリの中だけ)。測った後にテストは消した。

- **時間**: `RenderMeta::sections` の各境界 (小節 a) について、a の 2 小節前〜a+2 小節に掛かる配置 (アウフタクト込み、`param` の無いもの) が
  FX のトラック (1.2 の表の 14 種) に 1 つも無ければ「FX なし」。種類の偏り = 曲で一番多い FX のトラックの配置数の割合。
  ブレイクの音数 = 小節ごとに配置が掛かっている FX 以外のトラックの数 (3 以下が続く最長の小節数と平均)。
- **帯域**: セクションごとのモノ (L+R)/2 を 2 段 Butterworth のローパス (60・250・2000・8000 Hz) の差で 5 帯に分け、セクション全体比 (dB)。
- **空間**: S/M = Side (L−R) と Mid (L+R) のエネルギー比 (dB)。「穴」= 10 ms の枠の RMS がセクションの平均より 15 dB 以上小さい枠の割合。
  「減衰」= 局所の山から 250 ms 後の RMS の差 (dB、山ごとの中央値。小さいほど尾が残る)。リバーブ・ディレイの本数と値は譜面から数えた。

### 2.2 時間の隙間 [事実]

境界の種類ごと (29 ジャンル × 4 曲):

| 境界 | 数 | 前後 2 小節に FX なし |
|---|---:|---:|
| ビルド → ドロップ / ブレイク → ドロップ / ブレイク → ビルド | 168 / 37 / 54 | 0% / 0% / 0% |
| ドロップ → ブレイク | 93 | 13% |
| ヴァース → ビルド | 108 | 27% |
| ドロップ → アウトロ | 105 | 45% |
| セットアップ → イントロ | 93 | 53% |
| ドロップ → ヴァース | 91 | 57% |
| イントロ → ヴァース | 78 | **72%** |
| ヴァース → アウトロ | 11 | **73%** |

ジャンル別 (境界の数、FX なしの割合、FX の種類の数、一番多い種類とその割合、ブレイクで音数 3 以下が続く最長):

| ジャンル | 境界 | FX なし | 種類 | 一番多い | ブレイクの薄い区間 |
|---|---:|---:|---:|---|---:|
| chiptune | 34 | **50%** | **2** | chip_sweep **88%** | 0 |
| french-house | 31 | **42%** | 6 | rev_crash 50% | 0 |
| peak-time | 32 | **41%** | 7 | rev_crash 39% | 8 |
| prog-house | 30 | **40%** | 9 | rev_crash 31% | 8 |
| acid-techno | 28 | 39% | 7 | rev_crash 37% | 8 |
| minimal-techno | 30 | 37% | 6 | rev_crash 50% | — |
| detroit-techno | 30 | 33% | 6 | rev_crash **52%** | 8 |
| deep-house / piano-house / electro-house / hard-techno | 28〜43 | 28〜29% | 5〜9 | rev_crash 24〜48% | 0〜16 |
| acid-house / melodic-dubstep | 33 / 41 | 27% | 5 / 7 | rev_crash 48% / 40% | 4 / 16 |
| euphoric / j-core / psytrance / nu-disco / tech-house | 28〜44 | 25% | 6〜11 | 26〜43% | 0〜16 |
| rawstyle / synthwave / trap / eurobeat / happy-hardcore / gabber | 31〜54 | 21〜24% | 7〜10 | 21〜48% | 0〜16 |
| future-house / uplifting / big-room / future-bass / uk-hardcore | 33〜41 | 12〜19% | 8〜11 | 16〜32% | 0〜16 |

- ブレイクで音数 3 以下が 16 小節続く曲があるジャンル: electro-house・euphoric・gabber・hard-techno・melodic-dubstep・psytrance・rawstyle・
  uk-hardcore・uplifting (意図した「抜き」でもあるが、そこを埋める床 (アトモス) が無い)。
- 「イントロ → ヴァース 72%」が多い理由は確かめていない [推測: 重要度 1 の境界は 40% でしか置かず、イントロ/ヴァースの区切りの一部は
  作曲の計画 (`p.secs`) ではなく描画の区切りだけにある]。

### 2.3 帯域の隙間 [事実]

セクションの種類ごとの中央値 (29 ジャンル、dB、セクション全体比):

| セクション | <60 | 60–250 | 250–2k | 2k–8k | >8k |
|---|---:|---:|---:|---:|---:|
| ドロップ | −9.8 | −3.0 | −5.5 | −13.5 | −16.4 |
| ブレイク | −27.0 | −17.0 | **−1.0** | −11.1 | **−19.1** |
| ヴァース | −9.8 | −2.9 | −6.4 | −16.0 | −16.3 |
| イントロ | −8.2 | −2.1 | −7.7 | −18.3 | −18.1 |
| アウトロ | −8.5 | −2.1 | −7.8 | −18.2 | −18.2 |

中央値より 3 dB 以上薄い帯域 (250 Hz 以上だけ。低域の抜きは意図なので見ない):

| セクション | ジャンル (中央値との差) |
|---|---|
| ブレイク | **melodic-dubstep >8k −18.9 / 2k–8k −5.1**、peak-time >8k −8.0、hard-techno >8k −6.8 / 2k–8k −3.4、acid-techno >8k −5.6、synthwave 2k–8k −4.8、psytrance 2k–8k −3.9、detroit-techno >8k −3.6、french-house 2k–8k −3.0 |
| ヴァース | future-bass >8k −6.8、acid-house 250–2k −4.4 |
| イントロ | trap 250–2k −4.8、future-bass 250–2k −3.7 / >8k −4.1 |
| アウトロ | future-bass 250–2k −4.9、trap 250–2k −3.7 |
| ビルド | future-bass 250–2k −6.1 / 2k–8k −3.4、trap 250–2k −3.7 / 2k–8k −3.4、eurobeat >8k −5.3、j-core >8k −3.7 |

- ブレイクは中域だけで鳴っている (250 Hz〜2 kHz が全体の 8 割)。**ブレイクの 8 kHz 以上 (空気感) が最大の帯域の隙間**。シマーの高い尾・
  ノイズのアトモス・高域のチャイム/粒が効く場所。
- ドロップは帯域の偏りが小さい (3 dB 以上薄いジャンル無し)。ドロップに足すものは少なくてよい。

### 2.4 空間の隙間 [事実]

| セクション | S/M の中央値 | 狭いジャンル (中央値 −3 dB 以下) | 穴の中央値 | 穴の多いジャンル (5% 以上) |
|---|---:|---|---:|---|
| ドロップ | −7.9 | chiptune −18.6 | 0.0% | — |
| ブレイク | −3.7 | chiptune −25.5 | 0.2% | — |
| ヴァース | −12.0 | **acid-house −22.3・minimal −21.1・tech-house −19.9・piano-house −19.5**・uk-hardcore −15.6 | 0.1% | minimal 15%・tech-house 7% |
| イントロ | −14.0 | future-bass −17.7・synthwave −17.6 | 0.0% | — |
| アウトロ | −16.0 | french-house −19.7・happy-hardcore −19.8・j-core −19.5 | **5.9%** | french-house 11%・minimal 9%・peak-time・synthwave・tech-house 8%、他 15 ジャンルが 5〜7% |

- 残響の量: 1 曲のリバーブは平均 6.6 本 (size の最大 0.8〜0.9、mix の平均 0.19〜0.32、プリディレイ最大 20〜30 ms)、ディレイ 8.2 本 (全部ピンポン)。
  chiptune はリバーブ 0 (意図)。250 ms 後の減衰の中央値はドロップ 2.7・ブレイク 3.5・アウトロ 3.2 dB で、ジャンル差は小さい
  (尾の長さより「尾の質」と「床の有無」の差の方が大きい [推測])。
- アウトロの穴は DJ のミックスアウト用に薄くしているためで、全部を埋める必要は無い。ただし 10 ms 単位で無音に近い隙間が 6〜11% あるのは、
  リバーブ/ディレイの尾か薄い床 (アトモス) で繋ぐ余地 [推測]。

## 3. 外の定番 (調査)

| 項目 | 要点 |
|---|---|
| シマー | ピッチシフト (+12 半音) を長いリバーブの帰還路に入れ、回るたびに 1 オクターブ上の層が積み重なる。帰還 0.5 以上で典型の音。出力だけにずらすより帰還路に入れる方が複雑 (Valhalla・Sound On Sound) |
| モジュレーション付きプレート | Dattorro のプレート: プリディレイ → 帯域のローパス → 入力の拡散オールパス 4 本 → 8 の字の帰還 (左右の半分が互いに帰還)。タンクのオールパスの遅延を LFO でわずかに (44.1 kHz で約 12 サンプル) 揺らし、鳴きを防ぐ |
| ダッキングのリバーブ/ディレイ | wet を dry で下げる (ratio 4〜8、attack 0、release 40〜50 ms が目安)。歌っている間は wet が下がり、隙間で尾が出る。TC2290 のダッキングディレイが元祖 |
| ゲートリバーブ | 長いリバーブ (10 秒〜) を打撃でだけ開くゲートで短く切る。80 年代のスネア (シンセウェーブに合う) |
| リバースリバーブ | 音を逆にしてリバーブを掛けて書き出し、もう一度逆にする → 本体の前に尾が膨らむ「吸い込み」。ライザーの代わりになる |
| グラニュラー | 粒の長さ (長いほど滑らか、パッドなら 50〜100 ms)、密度 (重なりの数)、スプレー (位置・時刻の乱れ。無いと機械的な周期が聞こえる)、位置を LFO でゆっくり動かすと漂う床になる |
| ライザー/ダウンリフター | ノイズ + バンドパス/ハイパスのカットオフを上げる。100 Hz 以下を切ってキックとぶつけない。キックでサイドチェインして揺らし、オートパンで動かす。長さ・素材・向きを毎回変えて使い回しに聞こえないようにする。ダウンリフターはライザーの逆 |
| インパクト/サブドロップ | ライザーの終点にインパクト、新しいセクションの頭にサブの下降で重さを足す |
| イヤーキャンディ | 沈黙・隙間にコール&レスポンスで入れる、短いライザーとリバースはどのスタイルにも効く、曲に従属させ小さめに、オートメーションで目立たせる |

出典:
[Sound On Sound: Creating shimmer reverb effects](https://www.soundonsound.com/techniques/creating-shimmer-reverb-effects)・
[Valhalla Shimmer の項目](https://valhalladsp.com/?p=553)・
[Reason Studios: building shimmer reverb](https://reasonstudios.com/news/post/building-shimmer-reverb)・
[Dattorro: Effect Design Part 1](https://ccrma.stanford.edu/%7Edattorro/EffectDesignPart1.pdf)・
[Valley Audio Plateau](https://valleyaudio.github.io/rack/plateau)・
[MUMT618 Dattorro の解説](https://kaseypocius.github.io/MUMT618-DREV/how)・
[MusicRadar: How to sidechain reverb and delay](https://www.musicradar.com/tuition/tech/how-to-sidechain-reverb-and-delay-624916)・
[Sound On Sound: Duck tails](https://www.soundonsound.com/techniques/duck-tails)・
[Wikipedia: Gated reverb](https://www.wikipedia.org/wiki/Gated_snare)・
[iZotope: 5 popular production techniques (リバースリバーブ・ゲートリバーブ)](https://izotope.com/en/learn/5-popular-music-production-techniques-and-how-to-create-them?page=19)・
[Native Instruments: granular synthesis](https://www.native-instruments.com/blogs/blog/granular-synthesis)・
[iZotope: The basics of granular synthesis](https://www.izotope.com/en/learn/the-basics-of-granular-synthesis)・
[Violet Recording: How to make risers and sweeps](https://violetrecording.com/how-to-make-risers-and-sweeps/)・
[MusicRadar: white noise sweeps](https://musicradar.com/tuition/tech/how-to-perfect-your-white-noise-sweeps-641615)・
[Attack Magazine: Essential transition FX](https://www.attackmagazine.com/technique/tutorials/essential-transition-fx-technique-masterclass/)・
[Sweetwater: 5 transition effects](https://www.sweetwater.com/insync/5-transition-effects-to-spice-up-your-music/)・
[MusicRadar: Ear candy DAW tricks](https://www.musicradar.com/how-to/ear-candy-daw-music-production-tricks)・
[Audient: Ear candy production tips](https://audient.com/tutorial/ear-candy-production-tips/)・
[MusicRadar: 10 steps to more effective transitions](https://www.musicradar.com/tuition/tech/10-steps-to-more-effective-transitions-605656)

## 4. 案

分類: (i) 既存のプラグインに項目を足す / (ii) 新しいプラグイン / (iii) 作曲の側の新しい FX の型 (プラグインは今のまま) / (iv) 仕組みの追加。
「既定で出力不変」= 新しい項目の既定値で今の PCM と 1 サンプルも変わらない (計算の順を変えない。docs/compose_parallel.md 13.4 の 2 段)。

| # | 分類 | 案 | 埋まる隙間 (2 章) | 作業量 | 影響範囲 |
|---|---|---|---|---|---|
| 1 | iii | **空いている境界の FX**: イントロ → ヴァース・ドロップ → ヴァース・セットアップ → イントロ・ヴァース/ドロップ → アウトロに、既存の型 (短い rev_crash・rev_clap・downlift・riser の短い版) を、ジャンルの確率で置く。同じ曲で同じ型が続かないよう直前の型を避ける | 2.2 の 45〜73% → 20〜30% 目標。rev_crash の偏り | 小 (transition.rs の `boundary` の重要度 1 と、`TransitionDef` に項目) | 作曲だけ。項目を入れたジャンルのダイジェストが変わる。新しい乱数の系列で引けば他の配置は不変 |
| 2 | iii | **ディレイ/リバーブのスロー**: セクションの最後の拍で、主役 (lead・keys) の `fx.delay.mix`・`fx.reverb.mix` を 1〜2 拍だけ上げ、次の頭で戻す (オートメーションの clip だけ) | 2.2 のドロップ → ヴァース/ブレイク、2.4 のアウトロの穴 | 小 | 作曲だけ。主役にディレイ/リバーブが無いトラックは置かない |
| 3 | i | `reverb` に **mod** (コムの遅延を 0.5〜1 Hz で ±数サンプル揺らす、左右で位相を変える)・**duck** (入力の包絡で wet を下げる)・**freeze** (1 で入力を止め帰還 1) | 2.4 の狭さ (左右の相関が下がる)、長い尾の質。duck で密なドロップに長い尾を入れても濁らない | 小〜中 (リバーブ 1 ファイル + 既定 0) | WASM の再ビルド。既定 0 なら PCM 不変。使うジャンルを決める段で音が変わる。**入れた (2026-12-16、曲には未適用)**: 項目名は `modulation` (`mod` は Rust の予約語)・`duck`・`freeze`。値と計測は docs/plugins.md 4.1.37 |
| 4 | iii | 新しい FX トラック **atmos**: シンセの `Noise` (または pad の音) → バンドパス (LFO で 8〜16 小節かけて動く) → 長い変調リバーブ → width。ブレイク・イントロ・アウトロに薄く (−25〜−30 dB)。ブレイクでは高域寄り (4〜10 kHz) | 2.3 のブレイクの >8k (−19、最悪 −38)、2.2 のブレイクの薄い 16 小節、2.4 のアウトロの穴・ヴァース/イントロの狭さ | 中 (sound.rs にトラック、配置、ジャンルの項目) | 作曲だけ (3 の mod を使うなら 3 の後)。リバーブが 1 本増える |
| 5 | i | `delay` に **wow** (読み位置を 0.3〜1 Hz で ±0.5〜2 ms)・**drive** (帰還路の tanh)・**duck**・**offset** (右だけ時間を変える) | 2.4 のヴァースの狭さ、テープディレイの質 (synthwave・nu-disco・deep-house) | 小 | WASM の再ビルド。既定 0 で不変 |
| 6 | iii | **FX の型の追加** (今の音源とチェーンで): 短いノイズスイープ (riser を 1〜2 小節・バンドパスの掃引)、**リバースのリバーブ** (主役の最後の和音を `pad` で鳴らし、リバーブを掛けた尾を逆に…は音源の逆再生が要るので、近似は `Uplifter` + リバーブ)、テープストップ (`brake`) の 1 拍、ハイパスしたスネアロールの短い重ね | 2.2 の種類の数 (chiptune 2・french/piano/acid-house 5〜6)、rev_crash の偏り | 小〜中 (1 つずつ) | 作曲だけ |
| 7 | ii | **shimmer** (新プラグイン): 3 の変調リバーブの帰還路に、2 つの読み位置を交差フェードするピッチシフタ (+12 半音、粒 50〜100 ms) を入れる。項目 size・mix・shift・amount (帰還に混ぜるずれた音の量)・tone | 2.3 のブレイクの >8k、euphoric・uplifting・prog-house・melodic-dubstep・future-bass のブレイクのパッド/鍵盤 | 中 | 新しい WASM 1 本。使うトラックだけ。既存は不変 |
| 8 | ii | **grain** (新プラグイン): 入力を 2〜4 秒の輪のバッファに書き、粒 (50〜200 ms、ハン窓) を密度 4〜16・位置の乱れ (スプレー)・±12 半音の乱れで読み出す。freeze で書き込みを止める | 4 の atmos の素材 (pad を粒にした床)、ブレイク・アウトロ | 中 | 新しい WASM 1 本。乱数は create の seed (決定的) |
| 9 | i | `reverb` に **gate** (hold ms の後で wet を急に閉じる) | synthwave のスネア (80 年代)、ゲートの効いたスタブ | 小 | 既定 0 で不変 |
| 10 | ii | **plate** (Dattorro、新プラグイン。`reverb` は変えない) | 尾の質 (プレート風のリード・スネア) | 中 | 新しい WASM 1 本 |
| 11 | iv | **センド/バス**: 譜面に `buses: [{name, fx}]`、トラックに `sends: {bus: 量}`。描画でバスの入力に足し、バスのチェーンを通してマスターの前で足す | 曲全体で同じ空間 (今はトラックごとに 5〜8 本の別々のリバーブ)、リバーブの本数 (CPU) | 大 (core の譜面・描画・YAML・GUI・DJ のステム) | 書かなければ不変。ただし譜面の形式の追加で影響が広い |

### 4.1 最小の実装の方針 (アルゴリズム)

- **3 reverb の mod**: 8 本のコムの読み位置を `base + depth·sin(2π·rate·t + φ_k)` にし (φ_k はコムごとにずらす、右は +π/2)、線形補間で読む。
  depth = mod × 8 サンプル、rate 0.3〜1.1 Hz をコムごとに固定。mod = 0 のときは今の整数の読み位置の道をそのまま通る (分岐で PCM 不変)。
- **3 reverb の duck**: 入力 x の包絡 `e += (|x| − e)·(attack か release の係数)` を取り、wet に `1 / (1 + duck·k·e)` を掛ける。duck = 0 で掛けない。
- **3 reverb の freeze**: freeze ≥ 0.5 で入力を 0、帰還を 1.0、damp を 0。切り替えは 32 サンプルの制御ブロックで直線に (クリック防止)。
- **4 atmos**: `synth(Wave::Noise)` を 1 音、セクションの長さで鳴らす。`filter` の bandpass の cutoff をオートメーション (8〜16 小節で上下)、
  `reverb {size 0.95, mix 0.6, mod 1, lowcut 300}` → `width 1.6` → キックで弱い `duck`。音量はセクションの RMS より 25〜30 dB 下を目安に計測で決める。
- **7 shimmer**: 帰還路 `fb = reverb_tail` を、2 つの読み位置 (速さ 2 倍 = +12 半音で前進、周期 N = 4096 サンプル、位相を N/2 ずらす) から
  三角窓で交差フェードして読み出し、`fb·(1−amount) + shifted·amount` を入力に足す。ずれた音にローパス (tone) を掛けて鳴きを抑える。
- **8 grain**: 輪のバッファ 4 秒。粒の発生間隔 = 長さ / 密度 (± スプレー)、粒ごとに開始位置 = 書き込み位置 − (遅れ + 乱れ)、
  速さ = 2^(半音/12)、ハン窓。乱数は create の seed (`Vec<u64>`) から作る xorshift (決定的)。
- **1・2・6 (作曲)**: 新しいラベルの乱数の系列 (`Rng::new(p.seed, "space-fx")` など) で引き、`TransitionDef` の新しい項目は既定 0
  (`TransitionDef::DEFAULT` に足す。ジャンルのファイルは段 2 で値を入れたものだけ)。

### 4.2 CPU の目安 [推測]

今の描画は 1 曲 (約 4 分) が 1 スレッドで約 15 秒 (計測のテストの所要から逆算。解析込み)。リバーブは 1 本あたりコム 16 + オールパス 8 の
読み書きで、1 曲に 6〜8 本ある。

| 案 | 増える処理 | 1 曲あたり (目安) |
|---|---|---|
| 1・2・6 | 配置・オートメーションが数個 | ほぼ 0 |
| 3 mod | コムの読みが補間 (2 読み) + sin の表引き | mod を使うリバーブ 1 本で今の 1.3〜1.5 倍 |
| 4 atmos | ノイズ 1 音 + フィルタ + リバーブ 1 本 | +3〜5% (リバーブ 1 本ぶん) |
| 7 shimmer | リバーブ 1 本 + 読み 2 本 | リバーブ 1.3 本ぶん |
| 8 grain | 粒 16 本 × 補間の読み | リバーブ 1 本と同程度 |
| 11 バス | リバーブをバスに寄せれば減る | 6〜8 本 → 2〜3 本で −10〜20% の見込み |

描画のテスト (全ジャンル 870 秒) に効くのは atmos を多くのジャンルに入れたときだけ。1 本ずつの追加なら数 % に収まる見込み。

## 5. 優先順位

効果 (2 章の数字のどこが埋まるか) ÷ (作業量 + 影響範囲) で並べた:

| 順 | 案 | 理由 |
|---:|---|---|
| 1 | 1 空いている境界の FX + 2 スロー | 一番大きい隙間 (境界の 45〜73% が空) を、プラグインを変えずに埋める。ダイジェストで影響を確かめやすい |
| 2 | 3 reverb の mod・duck・freeze | 小さい変更で、4・7 の土台になる。既定で不変 |
| 3 | 4 atmos | ブレイクの高域 (−19〜−38 dB)・薄い 16 小節・アウトロの穴・ヴァースの狭さを 1 つで埋める |
| 4 | 6 FX の型の追加 | rev_crash の偏り (〜52%) と種類の少ないジャンル (chiptune 2、5〜6 のハウス系) |
| 5 | 7 shimmer | 2 と 4 の後で、トランス・メロディック系のブレイクの「上の空気」を足す |
| 6 | 5 delay の wow・drive・duck・offset | synthwave・nu-disco・deep-house の質。効果は計測しにくい |
| 7 | 8 grain | 4 の素材を豊かにする。単体では使いどころが少ない |
| 8 | 9 gate・10 plate | ジャンルの色付け (synthwave)。急がない |
| 9 | 11 センド/バス | 効果は大きいが core・形式・GUI・DJ に広がる。WASM の実行時読み込み・プラグイン化の後に別の調査で |

## 6. 最初の 3 つの作業 (依頼文の骨子)

### 6.1 作業 1: 空いている境界の FX とスロー (作曲だけ)

```
目的: セクションの変わり目の前後 2 小節に FX が無い境界 (イントロ→ヴァース 72%・ドロップ→ヴァース 57%・セットアップ→イントロ 53%・
ドロップ→アウトロ 45%。docs/space_fx_plan.md 2.2) を 20〜30% まで減らし、rev_crash への偏りも下げる。
- 段 1 (出力不変): TransitionDef に項目 (例 small: 重要度 1 の境界の型と確率の表、throw: スローの確率) を足し、DEFAULT は今と同じ出力。
  新しい乱数の系列 Rng::new(p.seed, "space-fx") で引き、"transition" の系列から引く回数を変えない。ダイジェストが 1 行も変わらないこと。
- 段 2 (ジャンルの値): 重要度 1 の境界に既存の型 (短い rev_crash 2 拍・rev_clap 1 拍・riser 1〜2 小節・downlift 4 拍) を、
  直前の境界と同じ型を避けて置く。スロー: ドロップ→ヴァース/ブレイク/アウトロの直前 1 拍で、lead (無ければ keys) の fx.delay.mix を
  今の値 → 0.5 前後に上げて次の小節頭で戻す (ディレイの無いトラックには置かない)。
- 対象: まず FX なしの多い 6 ジャンル (french-house・peak-time・prog-house・acid-techno・minimal-techno・detroit-techno)。
- 計測: 2.1 の測り方 (境界ごとの FX の有無・型の割合) を、変えたジャンル × seed 1〜4 で前後比較して文書 (docs/space_fx_plan.md の 9 章に追記)。
- テスト: 作曲だけ + 変えたジャンルの描画 (IBGM_GENRES)。ダイジェストは変えたジャンルだけ変わること。
```

### 6.2 作業 2: reverb の mod・duck・freeze (プラグインだけ、既定で不変)

**入れた (2026-12-16)**。docs/plugins.md 4.1.37。決めた値: modulation は 1 で ±12 サンプル @44.1 kHz・コムごとに 0.3〜1.1 Hz (ピッチの揺れ 3.3 セント以下)、
duck は包絡のアタック 1 ms・リリース 50 ms・wet × 1 / (1 + duck·16·e)、freeze は 0.5 以上で入力 0・帰還 1・damp 0 (切り替え 32 サンプル)。
(b) の「左右の相関が下がる」は当たらなかった (Freeverb の左右は mod 0 でも相関 0.007)。代わりに尾の鳴き (スペクトルの尖り 14.7 → 11.7 dB) で確かめた。
4.2 の CPU の見積もり (mod で 1.3〜1.5 倍) は実測 1.9 倍。

```
目的: 空間系の土台。plugins-src/builtin/reverb に mod (0〜1)・duck (0〜1)・freeze (0/1) を足す。既定 0 で PCM が今と 1 サンプルも同じ。
- ParamDesc は末尾に足す (譜面の書き出しの順を変えない)。mod = 0 のときは今の読みの道を通る (分岐)。
- アルゴリズムは docs/space_fx_plan.md 4.1。mod は線形補間の読み + コムごとに固定の rate・位相。freeze の切り替えは直線で。
- テスト: プラグインのクレートのテストに (a) 既定値で今の出力と一致 (固定の入力で数サンプルの値を比べる)、(b) mod 1 で左右の相関が下がる、
  (c) duck 1 で入力が大きい間 wet が下がる、(d) freeze で入力を止めても尾が 10 秒以上残り、発散しない (NaN・±1 超え無し)。
- cargo xtask plugins で .wasm と .src を更新。baseline.sh compare で全曲一致 (曲を変えない変更)。
- docs/plugins.md の reverb の項目と docs/sound_design.md の「リバーブの使い分け」に 1 行ずつ。
```

### 6.3 作業 3: FX トラック atmos (作曲、作業 2 の後)

```
目的: ブレイクの 8 kHz 以上 (中央値 −19 dB、melodic-dubstep −38・peak-time −27・hard-techno −26)、ブレイクで音数 3 以下が 16 小節続く区間、
アウトロの穴 (中央値 6%)、ヴァース/イントロの狭さ (S/M −12〜−14 dB) を薄い床で埋める (docs/space_fx_plan.md 2.3・2.4)。
- 段 1: SoundDef に atmos (None が既定) を足し、None なら何もしない (ダイジェスト不変)。
- 段 2: トラック atmos = synth(Noise) 1 音/セクション → filter (bandpass、cutoff を 8〜16 小節で上下するオートメーション) → reverb
  (size 0.95・mix 0.6・mod 1・lowcut 300) → width 1.6 → kick で弱い duck。置くのはブレイク・イントロ・アウトロ (ジャンルで選ぶ)。
  ブレイクは高域寄り (中心 4〜10 kHz)、イントロ/アウトロは中域寄り。乱数は新しい系列 "atmos"。
- 音量: セクションの RMS より 25〜30 dB 下を初期値に、帯域 (2.1 の 5 帯) と S/M を前後で測って決める。モノラル化 −1.5 dB の上限を守る
  (stereo_width_and_mono)。音量のテスト (*_loudness) が外れないこと。
- 対象: まず 4 ジャンル (melodic-dubstep・peak-time・hard-techno・uplifting)。
```

## 7. ユーザーに決めてもらう点 (選択式の質問の案。先頭が推奨)

1. **最初に手を付ける範囲は?**
   - 境界の FX とスロー (作曲だけ) から (推奨)
   - リバーブの項目 (変調・ダッキング・フリーズ) から
   - 両方を並行で (別の担当、触るファイルは重ならない)
2. **空いている境界を埋める強さは?**
   - FX なしを 20〜30% まで (半分の境界は静かなまま。推奨)
   - ほぼ全部の境界に何か置く (10% 以下)
   - ジャンルごとに決める (ハウス・テクノ系は控えめ、トランス・ハード系は多め)
3. **アトモス (薄い床のノイズ/パッド) を入れるセクションは?**
   - ブレイクとアウトロ (推奨)
   - ブレイクだけ
   - ブレイク・イントロ・アウトロ・ヴァース (広く薄く)
4. **新しいプラグインはどれを先に?**
   - シマー (トランス・メロディック系のブレイクの高域。推奨)
   - グラニュラー (アトモスの素材)
   - プレート (Dattorro) とゲートリバーブ (synthwave の色)
5. **センド/バス (曲で共有するリバーブ) は?**
   - 今は入れず、挿し込みのまま進める (推奨)
   - 調査だけ先に (形式・描画・GUI・DJ への影響の文書)
   - 今回の作業に含める
6. **チップチューンは?**
   - 対象外 (時代の制約として今の 2 種のまま。推奨)
   - LFSR の範囲で型を 1〜2 個足す (短い下降・ノイズのスネアロール)

## 8. 将来の候補 (今回は対象外)

- ブラス・生楽器風の音色 (シンセブラス・ホーンのスタブ): docs/preset_plan.md の 4 章の延長 (プリセット) で。ユーロビート・nu-disco・
  synthwave・french-house の合いの手に効く見込み [推測]。
- ボーカルチョップ風の合成 (フォルマントのフィルタが要る。preset_plan.md 4.3 の「フォルマント」と一緒に)。
- シンセの音の逆再生 (リバースのパッド・本物のリバースリバーブ): preset_plan.md 4.3 の「リバース」。ドラムには `reverse` がある。

## 9. 確かめていないこと

- 計測は 29 ジャンル × seed 1〜4 の 116 曲だけ。境界の「FX」はトラック名で数えた (crash は別に数えた。境界の頭の小節の crash は FX なしの
  境界には 1 つも無かった)。スネアロール・フィルは FX に数えていない。
- 「穴」「減衰 250 ms」は粗い指標で、リバーブの尾の長さそのものではない。リバーブの RT60 (size ごとの実際の長さ) は測っていない。
- イントロ → ヴァースで FX が少ない理由 (計画の区切りと描画の区切りの違い) は確かめていない (2.2)。
- CPU の目安 (4.2) は計算の量からの見込みで、実測していない。
- 試聴はしていない。atmos・スローの音量は計測と試聴で決める必要がある。

## 10. 実装 1: 空いている境界の FX とスロー (2026-12-16)

6.1 の作業 1 を、ユーザーの決定「埋める強さはジャンルごとに (ハウス・テクノ系は FX なしの変わり目 30〜40%、トランス・ハード系・big room は
10〜20%)、chiptune は対象外」で入れた。作曲の側だけ (プラグインは変えていない)。

### 10.1 下地 (出力不変)

- `GenreDef::space: Option<&'static SpaceDef>` (既定 None)。`SpaceDef` (transition.rs) の項目:
  `at` (向かう先のセクション → 確率。前後 2 小節に変わり目の FX が無い境界にだけ置く)・`up` (盛り上がる境界 = ドロップ以外からの境界の、
  小節頭で終わる吸い込みの型と重み)・`down` (落ち着く境界 = ドロップからの境界の、小節頭から鳴る型と重み)・`swap` (既存の 2・4 拍の
  リバースシンバルを `up` の別の型に替える確率。ドロップの頭と転調の予兆は替えない)・`throw` (スローの確率)。
- `transition::space` (乱数 `space-fx`) を `orch_fills` の後に、`transition::throws` (乱数 `space-throw`) を譜面にした後に呼ぶ。
  既存の乱数の系列は 1 回も余計に引かない。置かない所: ギャップ・キメ・ロール・既存の合いの手やインパクト等のある小節 (`orch_busy`)、
  吸い込みの型はスネアのフィルの小節にも置かない。同じ型が続かないよう直前に置いた型を避ける。
- 新しい型 (トラック。値のあるジャンルだけ作る): `riser_short` (ドラムの Riser を 5 度上げて 600 Hz〜12 kHz のバンドパスの掃引を 1 小節、
  小節頭で終わる)・`fall_short` (同じく Fall の下降を 1 小節、小節頭から)。チェーンは eq (hp 400) → ディレイの尾 (0.5 / 0.75 拍、mix 0.25) →
  width 1.4 と、ステレオの段のオートパン (他の FX と同じ)。リバーブは足さない (1 曲 7 本の上限は変わらない)。音程が無いのでスケールの制約は無い。
- 段 1 のコミットで全 29 ジャンルのダイジェストが変わらないことを確かめた。

### 10.2 スロー

- 計画では「lead の `fx.delay.mix` をドロップの最後で上げる」としたが、**ダンス系のドロップは既に lead のディレイを最後の 2 拍で投げている**
  (`dance_section` の `delay_throw`。1.2 の棚卸しで見落としていた)。そこで重ねず、**リバーブスロー**にした: ドロップの終わり (次がヴァース・
  ブレイク・アウトロ) で、主旋律 (lead、無ければ他の旋律のトラック) の最後の 1 音が最後の 1 小節に始まり、次のセクションの 1 小節目の
  終わりまで次の音が無いとき、その音の頭から `fx.reverb.mix` を 0.5 に段差で上げ、次のセクションの 1 小節目の終わりから 2 拍で元の値に戻す。
  リバーブの入力は常に直接音なので、上げている間に聞こえる残響はほぼ最後の 1 音の尾になる。前後は既存のオートメーションの線に繋ぎ
  (描画のレーンと同じ補間で前後の値を求める)、スローの間に既存の `fx.reverb.mix` の点があるトラックには置かない。clip 名は `throw_*`。

### 10.3 ジャンルごとの値と根拠

| ジャンル | 側 | at (向かう先: 確率) | 型 (up / down) | swap | throw |
|---|---|---|---|---|---|
| french-house | 控えめ | アウトロ 0.15 | 控えめの土台 | 0.4 | 0.5 |
| peak-time | 控えめ | アウトロ 0.1 | 〃 | 0.4 | 0.5 |
| prog-house | 控えめ | ヴァース 0.1・アウトロ 0.1 | 〃 | 0.4 | 0.5 |
| acid-techno | 控えめ | アウトロ 0.1 | 〃 | 0.4 | 0.5 |
| minimal-techno | 控えめ | アウトロ 0.05 | 〃 | 0.4 | 0.5 |
| detroit-techno | 控えめ | アウトロ 0.05 | 〃 | 0.4 | 0.5 |
| uplifting | 多め | イントロ・ヴァース・アウトロ・ビルド・ブレイク 0.1 | 多めの土台 | 0.3 | 0.6 |
| big-room | 多め | 同 0.15 | 〃 | 0.3 | 0.6 |
| euphoric | 多め | 同 0.3 | 〃 | 0.3 | 0.6 |
| hard-techno | 多め | 同 0.4 | 〃 | 0.3 | 0.6 |

- 控えめの土台 (`SPACE_CALM`): up = riser_short 1.5・rev_clap 1・rev_kick 0.5・rev_crash 0.5、down = fall_short 1.5・downlift 1。
- 多めの土台 (`SPACE_BUSY`): up = riser_short 1.5・uplift 1・rev_clap 1・rev_crash 0.5、down = downlift 1・fall_short 1・impact 0.5。
- 根拠 [出典あり]: フィルタを掛けたノイズのスイープは「ライザーの代わりにテクノでも使える基本の繋ぎ」で、ディレイ/リバーブに送って
  溝になじませる ([MusicRadar: synth sweep FX](https://www.musicradar.com/how-to/synth-sweep-fx)・
  [Attack Magazine: Essential transition FX](https://www.attackmagazine.com/technique/tutorials/essential-transition-fx-technique-masterclass/))。
  テクノの効果は「リターンのリバーブ/ディレイに打楽器を投げて尾を使う」「長いリバーブの尾を逆にして繋ぎにする」
  ([MusicRadar: techno effects](https://www.musicradar.com/how-to/techno-effects))。トランスは 8・16 小節の区切りにリバースシンバル、
  ブレイクに入るとダウンリフター、頭の 1 拍にインパクト ([MusicRadar: 26 trance tips](https://www.musicradar.com/tuition/tech/26-trance-tips-34006)・
  [MusicRadar: 10 steps to more effective transitions](https://www.musicradar.com/tuition/tech/10-steps-to-more-effective-transitions-605656))。
  フレンチハウスはフィルタそのものが主役で、スイープは強調したい所だけに絞る
  ([MusicRadar: 9 ways to create better transitions](https://www.musicradar.com/tuition/tech/9-ways-to-create-better-transitions-641798)・
  [Splice: filter house](https://splice.com/blog/filter-house-history-ingredients-techniques))。どの解説も「毎回の変わり目に置くと予想が付いて
  効かなくなる」と控えめを勧める。
- [推定]: 確率の数字・型の重み・どのジャンルをどちらの土台にするかは、上の一般論とユーザーの決定 (強さの範囲) から決めた推定。ジャンルごとに
  「どの境界に何を置くか」を書いた制作の解説は見つからなかった。確率は seed 1〜20 の計測 (10.4) で範囲に入るように合わせた。

### 10.4 前後の表 (値を入れた 10 ジャンル × seed 1〜20、`space_fx_report`)

| ジャンル | FX なし 前 → 後 | 型の数 前 → 後 | 一番多い型 前 → 後 | スロー (20 曲) |
|---|---|---|---|---:|
| french-house | 34% → 33% | 7 → 9 | rev_crash 48% → rev_crash 33% | 27 |
| peak-time | 32% → 32% | 7 → 8 | rev_crash 42% → rev_crash 28% | 24 |
| prog-house | 34% → 32% | 9 → 11 | rev_crash 45% → rev_crash 31% | 27 |
| acid-techno | 32% → 32% | 7 → 8 | rev_crash 45% → rev_crash 28% | 29 |
| minimal-techno | 32% → 32% | 6 → 7 | rev_crash 50% → rev_crash 34% | 28 |
| detroit-techno | 31% → 31% | 7 → 8 | rev_crash 44% → rev_crash 29% | 25 |
| uplifting | 14% → 13% | 12 → 13 | rev_crash 22% → orch 20% | 29 |
| big-room | 17% → 15% | 12 → 13 | orch 20% → orch 20% | 28 |
| euphoric | 21% → 16% | 12 → 14 | rev_crash 19% → fall 17% | 32 |
| hard-techno | 24% → 17% | 8 → 11 | rev_crash 39% → rev_crash 31% | 36 |

境界の種類ごと (同じ 10 ジャンル × seed 1〜20): ドロップ → ブレイク 23% → 22%、ドロップ → アウトロ 55% → 50%、ドロップ → ヴァース 60% → 58%、
イントロ → ヴァース 43% → 42%、セットアップ → イントロ 55% → 50%、セットアップ → ヴァース 55% → 41%、ヴァース → ビルド 14% → 13%
(ドロップの頭・ブレイク明けは前後とも 0%)。全 29 ジャンル × seed 1〜4 の表 (2.2 と同じ取り方) は、値を入れていない 19 ジャンルは
2.2 と同じ数字 (ダイジェスト不変)。

- **seed 1〜20 で見ると、控えめの 6 ジャンルは入れる前から 31〜34% で目標の範囲に入っていた** (2.2 の 37〜42% は seed 1〜4 だけの数字)。
  そのため控えめの側は「空いている境界を少し埋める」より「型の偏りを減らす (rev_crash 42〜50% → 28〜34%)」と「スロー」が主な変化。
  埋める確率をこれ以上上げると 30% を割る。
- テスト `space_fx_targets` (seed 1〜20): 控えめは FX なし 30〜40%、多めは 10〜20%、型 3 種以上・一番多い型 40% 以下・スロー 1 回以上。
  値の無いジャンルは `space` が None (出力不変はダイジェストで見る)。

### 10.5 残りのジャンル (今回は既定のまま) と次に入れるときの値の案 [推定]

| ジャンル | 側の案 | 案 |
|---|---|---|
| deep-house・piano-house・tech-house・acid-house | 控えめ | 控えめの土台、アウトロ 0.1。rev_crash 39〜48% なので swap 0.4 が主 |
| electro-house・future-house・nu-disco・synthwave | 控えめ〜中 | 控えめの土台に impact を足さない。synthwave は rev_crash 47% → swap 0.4 |
| melodic-dubstep・future-bass・trap | 中 | ハーフタイムのブレイクが長いので downlift・fall_short を down に。スローはリバーブが長めの鍵盤にも |
| psytrance・j-core | 多め | 多めの土台、0.2 前後 |
| rawstyle・gabber・happy-hardcore・uk-hardcore | 多め | 多めの土台、0.2〜0.3。rawstyle は別の担当の変更の検証後に |
| eurobeat | 対象外の案 | オケヒの合いの手が既に多い (orch 61%)。入れるなら swap だけ |
| chiptune | 対象外 | ユーザーの決定 (今の 2 種のまま) |

### 10.6 音量と確かめていないこと

- 音量 (値を入れた 10 ジャンルの `*_loudness`、計 115 曲): RMS の平均 −15.58 → −15.57 dBFS (最小 −16.67 → −16.62、最大 −14.60 → −14.60)、
  peak は前後とも −1.00、モノラル化の最小は前後とも −1.02 dB。描画のテスト (`tests::render`、10 ジャンル) は全部通る。
- 試聴はしていない。短いスイープの音量 (0.1)・スローの mix 0.5 は計測と既存の FX の値からの推定。
- 境界の「FX」はトラック名で数えた (2.1 と同じ)。スネアのフィル・ロール、スローは数えていない。
- データのジャンル (YAML) からは `space` を書けない (組み込みのジャンルだけ)。

## 11. 実装 2: 残りのジャンルへ広げる (2026-12-17)

10 章の仕組み (`SpaceDef`・`SPACE_CALM`・`SPACE_BUSY`、`transition::space`・`throws`) を、値の無かった 20 ジャンルのうち 18 ジャンルに入れた。
std (共通の関数・表の値) は変えていない。ジャンルのファイルに `space: Some(&SPACE)` と `const SPACE` を足しただけで、ダイジェストが
変わったのは入れた 18 ジャンルだけ (10 章の 10 ジャンルと、外した 2 ジャンルは不変)。

### 11.1 入れる前に数えた (seed 1〜20、`space_fx_report`)

10.5 の案は seed 1〜4 の 2.2 の数字が前提だったが、seed 1〜20 で数え直すと、ハウス系・中の側の 10 ジャンルは**入れる前から FX なしの境界が
30% を下回っていた** (18〜29%)。控えめの目標 (30〜40%) は「埋めすぎない」範囲なので、ここに境界の FX を足すと目標から遠ざかる。
そこでジャンルを 3 つに分けた:

| 側 | ジャンル | 値 |
|---|---|---|
| 控えめ (30〜40%) | synthwave | `SPACE_CALM`、アウトロだけ 0.1 (入れる前 33% で下の方なので、ヴァースには足さない) |
| 埋まっている (足さない) | deep-house・piano-house・tech-house・acid-house・nu-disco・electro-house・future-house・melodic-dubstep・future-bass・trap | `at` を空に (境界の FX は足さない)、`swap` 0.4・`throw` 0.5 は `SPACE_CALM` のまま |
| 多め (10〜20%) | psytrance 0.5・gabber 0.5・j-core 0.35・rawstyle・happy-hardcore・breakbeat-hardcore 0.3・uk-hardcore 0.2 | `SPACE_BUSY` の型の表、イントロ・ヴァース・アウトロ・ビルド・ブレイクに表の確率 (gabber はイントロを除く) |

描画の検査に当たった点と、FX の側で直したこと (基準は変えていない):
- **原因は FX の音量ではなく、音源の乱数のずれ** [事実]: 描画は各トラックの音源の乱数をトラックの番号から決め
  (`crates/core/src/render.rs` の `seed ^ (ti + 1) * 0x9E3779B9`)、作曲は空のトラックを最後に消す (`compose.rs` の `retain`)。
  そのため、それまで空だった FX のトラック (短いライザー・アップリフターなど) に 1 つでも置くと、その後ろのトラックの番号が 1 つずれ、
  乱数を使う音源 (ノイズなど) の鳴り方が曲全体で引き直される。psytrance の検査の曲では、
  置き換えた FX は最初のドロップの中だけなのに、セットアップから全セクションの左右の差が 0.05〜0.3 dB 動いた (FX を消して描画しても同じ値)。
  10 章の 10 ジャンルでも同じことが起きているが、当たらなかった。
- psytrance: 上のずれで `stereo_width_and_mono` のビルドの左右の差が 2.25 → 2.56 dB (基準 2.5) になった。吸い込みの型を、多くの曲で
  既に使われているトラックの型 (リバースクラップ・リバースキック・リバースシンバル) だけにした (検査の曲は 2.25 dB に戻る)。
- gabber: イントロの頭に短いライザーを置いた曲で、同じずれで `gabber_loudness` の peak が −1.08 → −1.67 dBFS (基準 −1.3) になった。
  `at` からイントロを外し、残りを 0.5 にした (検査の曲の変化はスローだけになり、peak は入れる前と同じ)。
- melodic-dubstep: 曲ごとの音量のばらつき (`melodicdubstep_loudness`、基準 1.5 dB) が 1.46 → 1.50 dB になった。`up` からリバースキックを
  外して 1.49 dB (同じずれによる [推定]。余裕は小さいまま)。
- 根本の直し (トラックの番号でなく名前から乱数を決める・FX のトラックを後ろに置く) は、全ジャンルの音が変わるので今回はしない。
  今後もジャンルに FX を足すと、固定の seed の描画の検査が「音源の引き直し」で当たることがある。

- 埋まっている側の変化は「既存の短いリバースシンバル (2・4 拍) の 4 割を別の吸い込みの型 (短いライザー・リバースクラップ・リバースキック)
  に替える」と「ドロップの終わりのリバーブのスロー」だけ。置き換えは同じ境界の中なので FX なしの割合は変わらない。
- 対象から外した 2 ジャンル:
  - **chiptune**: ユーザーの決定 (7 章の 6、今の 2 種のまま。`space` も Family::Chip を素通りする)。FX なし 52% は時代の制約として残す。
  - **eurobeat**: FX なし 17% で多めの範囲に既に入っており、FX の 62% がオケヒの合いの手 (ジャンルの印)。swap は rev_crash にしか
    効かないので偏り (オケヒ) は下がらず、境界の FX を足すと合いの手と重なる。キメ (回答 7) の前後の扱いも崩したくないので入れない。
- 回答との照合: 各ジャンルの `docs/genres/<id>.md` に、変わり目の効果音を禁じる・決める回答は無かった (prog-house の「ブレイク → ビルドに
  吸い込み無し」のような決まりは 10 章のジャンルだけ)。gabber の「リフの入りの直前のキック抜き」(`entry_cue`)・rawstyle の
  ミッドイントロの頭のインパクトは、既存の FX のある境界なので `space` は置かない (前後 2 小節に FX がある境界は対象外)。
- リバーブは足していない (スローは既存のリバーブの mix のオートメーションだけ)。rawstyle・synthwave の 1 曲 7 本の上限はそのまま。
  ドロップ直前の全体の無音は FX を足すだけなので長くならない。

### 11.2 前後の表 (seed 1〜20、`space_fx_report`)

| ジャンル | 側 | FX なし 前 → 後 | 型の数 前 → 後 | 一番多い型 前 → 後 | スロー (20 曲) |
|---|---|---|---|---|---:|
| synthwave | 控えめ | 33% → 32% | 8 → 10 | rev_crash 36% → rev_crash 27% | 19 |
| deep-house | 埋まっている | 28% → 28% | 8 → 9 | rev_crash 44% → rev_crash 31% | 21 |
| piano-house | 〃 | 24% → 24% | 8 → 9 | rev_crash 41% → rev_crash 29% | 16 |
| tech-house | 〃 | 27% → 27% | 8 → 9 | rev_crash 42% → rev_crash 31% | 16 |
| acid-house | 〃 | 29% → 29% | 6 → 7 | rev_crash 48% → rev_crash 33% | 13 |
| nu-disco | 〃 | 27% → 27% | 9 → 10 | orch 43% → orch 43% | 23 |
| electro-house | 〃 | 25% → 25% | 9 → 10 | rev_crash 22% → fall 18% | 21 |
| future-house | 〃 | 19% → 19% | 10 → 11 | rev_crash 23% → fall 19% | 25 |
| melodic-dubstep | 〃 | 27% → 27% | 8 → 9 | rev_crash 35% → rev_crash 25% | 23 |
| future-bass | 〃 | 18% → 18% | 10 → 11 | rev_crash 25% → fall 21% | 26 |
| trap | 〃 | 25% → 25% | 10 → 11 | rev_crash 22% → fall 20% | 24 |
| psytrance | 多め | 27% → 17% | 8 → 9 | orch 34% → orch 32% | 35 |
| j-core | 〃 | 25% → 19% | 11 → 12 | rev_crash 22% → fall 19% | 34 |
| rawstyle | 〃 | 22% → 17% | 10 → 12 | rev_crash 19% → rev_kick 17% | 12 |
| gabber | 〃 | 23% → 18% | 10 → 12 | rev_crash 22% → riser 19% | 33 |
| happy-hardcore | 〃 | 23% → 19% | 11 → 12 | fall 21% → fall 21% | 40 |
| uk-hardcore | 〃 | 19% → 15% | 11 → 13 | rev_crash 25% → rev_crash 20% | 36 |
| breakbeat-hardcore | 〃 | 22% → 18% | 11 → 13 | fall 21% → fall 21% | 41 |

- `space_fx_targets` に固定した: 控えめ (synthwave を足した 7 ジャンル) は 30〜40%、多め (7 ジャンルを足した 11 ジャンル) は 10〜20%、
  どれも型 3 種以上・一番多い型 40% 以下・スロー 1 回以上。埋まっている 10 ジャンルは `at` が空で FX なし 40% 以下、偏りは
  **rev_crash の割合** 40% 以下で見る (nu-disco はオケヒが 43% だが、ディスコのオケヒの合いの手はジャンルの印なので減らさない。
  swap は rev_crash にしか効かない)。値の無いジャンルは chiptune・eurobeat だけ。
- [推定]: 確率 (多めの 0.2〜0.5、synthwave の 0.1) は seed 1〜20 の計測で範囲に入るように合わせた。どのジャンルをどの側にするかは
  10.5 の案と、入れる前の数字 (30% を下回るか) で決めた。ジャンルごとの「どの境界に何を置くか」の制作の解説は 10.3 と同じく見つけていない。
