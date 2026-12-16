# Minimal Techno (`minimal-techno`) の作曲ルール

docs/new_genres.md N3.15・N4.3 の案を出発点に、実装の値で直したもの (2026-12-15)。

- 実装: `crates/compose/src/compose/genre/minimal_techno.rs` (`seed_salt`: 29、別名 `minimaltechno`、系統 `Group::Techno`)
- テストと基準: `crates/compose/src/compose/tests/genre/minimal_techno.rs`、曲全体を描画するテストは `tests/render/genre/minimal_techno.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/minimal-techno.txt`
- 土台: peaktime.rs (漸進型の構成・`tracks` で全トラックを作る形)、detroit_techno.rs (主題の数値の型・ライドの型 `RIDES` を借りる)、
  tech_house.rs (`arranged` でパッドを外す形)

**決め手**: 音数が極端に少ない。同時に鳴るパートが少なく、ドロップは主音だけの 1 小節のループ (10 章) と、短いクリック / ブリップの 2 小節のリフがカットオフの遅い動き・ステップ型 LFO・
1 音の要素の抜き差しで少しずつ変わる。和音はほぼ無い (1 音か空虚 5 度)。展開はゆっくりで山と谷の差が小さい。

## 1. テンポ・拍子・キー

- 124〜130 BPM (中央 127)、4/4。peaktime・detroit-techno・tech-house・proghouse・pianohouse と ±3 BPM で重なり、重ねる繋ぎの相手になる。
- スケール: 短調 0.5・ドリア 0.3・ミクソリディア 0.2 (短調系 8 割。`LIMITS.minor_max` 0.85)。
- 明るさの設定: リディア・長調・ミクソリディア・ドリア・短調 (detroit-techno と同じ)。転調しない。

## 2. 曲構成

- `Family::Dance`、構成の型 progressive。山 2〜3 つ (Two 0.4・Three 0.3・Rising 0.2・Early 0.1。`form_energy_curve` の型 4 種以上のため Early を足した)。
- 谷はキックを残すヴァースが主 (Groove16 0.55・Groove8 0.3・Br8 0.15)。ビルド 16 小節は 0.15、ドロップ直前の無音 0.05 (平らな形)。
- イントロはドラムから積む入りが主 (DrumsFirst 0.45)、アウトロは BeatOnly・Strip・FilterClose。

## 3. コード進行

- 1 和音の停滞が主、時々 VII・IV・VI へ (各和音 2 小節以上)。短調 6・長調 3・ミクソリディア 3。彩りは少し (`hook_colors` 0.3)。
- 鳴らすのは 1 音〜空虚 5 度だけ (7 章)。三和音の `chord_hit` などは共通の編曲 (アウトロ) が少し置く (和音の音の数の平均 1.91)。

## 4. ドラム

- キット `psy` (8 分以内で切れる乾いた短いキック、クリック強め)。新しいキット `minimal` は作らなかった (既存のキットで「乾いた短いキック」になるため)。
  キックは控えめ (`drum_mix.kick` 0.3)、主音に合わせる。
- 細く暗めのハット (`hat_vol` 0.2・`hat_lp` 9 kHz)。**ドロップのハットも 8 分が主** (`MIN_HAT`: 16 分は 1/5)。ビルドの後半の 16 分のハットも 8 分にする (`arranged`)。
- 弱いシャッフル: 16 分のスウィング 32 / 33 / 34 (/64 = 50 / 51.6 / 53.1 %) をハット・パーカッションに。
- パーカッション: 乾いたクリックの型 `mt_click`・`mt_click2` (2 小節に 3〜5 発) と detroit-techno の `dt_ride_off` (8 分の裏のライド)。音は高いリム /
  キットの低いリム / 短いライドから曲ごと。パーカッションは右 (0.45)、オープンハットは左 (-0.35) に振る (`mixed`)。

## 5. ベースライン

- サブに近い短いベース (`techno_bass`、カットオフ 190〜260 Hz、減衰 0.18)。型は拍の間に置く短い音 (`bass_deep`)・エレクトロのシンコペーション (`bass_electro`)・
  裏の「ン・タタ」(`bass_off16`)・付点 8 分 (`bass_dot8`)。rhythm.rs の型をそのまま使い、新しい型は足していない。

## 6. メロディ / リード

- **主題は短いクリック / ブリップのリフ** (`MINIMAL`): 1 小節に 3〜5 発の 16 分・8 分の短い音 (型 8 つ、どのジャンルとも共有しない)、音域は主音の 2 つ下から 5 度上、2 小節単位。
  輪郭は波・下行・谷型・波 (山型を入れない。小節頭のジグザグを避ける)。
- 音色 (曲ごと 3 つ): FM のブリップ (`techno_fm_pluck`)・saw のブリップ (`techno_pluck`)・パーカッシブなスタブ (`techno_perc_stab`)。どれも 2 声・減衰 0.14〜0.16。
  付点 8 分 (時々 8 分) の左右に跳ねるディレイとリバーブ (0.3) で余韻を作る。プレゼンス +5 dB (2.6 kHz)。
- **カットオフの遅い動き** (`mixed`): ドロップ 1000 → 2600 Hz、ヴァース・ビルド 800 → 1600 Hz、ほか (セットアップを含む) は 1200 Hz で固定。
- **ステップ型 LFO** (`SoundDef::step`): 曲の 5 割で、ドロップと後半のビルドにリフのカットオフ (1.0 oct)・レゾナンス (0.15)。少しずつ変わるのが決め手なので、
  テクノ系の既定 (3〜5 割) の上端にした。
- ビルドに主旋律の断片を詰める (`build_lead`)。`peak_tension` は 0。

## 7. 音色・編成

- **ドロップ・ヴァースにパッド・アルペジオを置かない** (`arranged` で共通の編曲の `pad` を外す)。パッドはイントロ・ブレイク・ビルド・アウトロだけで、
  三和音を空虚 5 度 (`[1 5 8]`) に替える。音色は暗く薄いドローン (`techno_drone`)。
- スタブ (`chords`): `techno_perc_stab` / `deep_stab` の短いヒット (減衰 0.18) を 1 音か空虚 5 度で 2 小節に 1〜3 発 (`mtstab_one`・`mtstab_two`・`mtstab_dub`)。
  付点 8 分のディレイで飛ばし、幅 1.8。ヴァースは後半だけ (900 Hz)、ドロップは 900 → 1800 Hz、ビルドは後半だけ。
- 山の 8 小節 (主旋律の最高音のブロック) だけ、まばらなブリップのアルペジオ (`fm_bell` を短く。8 分の裏 / 付点 8 分) を 1 つ足す (1 音の要素の抜き差しで山を作る)。
- `lead2` (最後のドロップの薄い重ね) は細い `techno_pluck`、`keys` は暗く短い `techno_keys`、`vox` は暗い `techno_vox`。
- crates/core のプリセット・キット、音源の WASM は足していない。

## 8. 単調さ回避

曲ごと: BPM、スケール (3)、リフの音色 (3)・スタブの音色 (2)・パーカッションの音 (3) と型 (3)、スタブの型 (3)、ベースの型、ハットの刻み (5)、スウィングの量 (3)、
ディレイの長さ (付点 8 分 / 8 分)、カットオフ、ステップ型 LFO の有無と段の型、構成。

## 9. 検証と実測

(2026-12-15、main 5341141 + この枝、Apple M4)

### 9.1 検査

- 作曲だけ: `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render` (共通の検査すべてと
  `minimal_techno_shape`)。描画: `IBGM_GENRES=minimal-techno ... tests::render` (`minimal_techno_loudness` と共通の描画の検査)。
- `minimal_techno_shape` (20 曲): 124〜130 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面、和音の音の数の平均 2.1 以下。
  同じ seed の peaktime・detroit-techno・tech-house のどれと比べても (20 曲の平均): ドロップで鳴るトラックの数が 1 以上少ない、1 小節あたりの発音数が 0.8 倍未満、
  和音の音の数が少ない、山と谷の編成の差が小さい。
- 基準 `LIMITS`: `minor_max` 0.85。キックは見ない。**例外にした共通の検査は無い**。

### 9.2 共通の検査で直したこと (どれも例外を足さずにジャンルの値で)

| 落ちた検査 | 原因 | 直し方 |
|---|---|---|
| `melody_quality` (ビルドがドロップより密) | ドロップのハットを 8 分にしたので、ビルドのロール + 16 分のハットが勝った | ビルドの 16 分のハットを 8 分に、スタブはビルドの後半だけ |
| `melody_quality` (2 度の平均 0.15〜0.22、同音 0.45、リズムの種類) | 音数 2〜4 の休符の多い型では経過音が入らない | 型を 1 小節 3〜5 発に、線の動き (Line) を多く、共通音の動きを減らす |
| `climax_alignment` (0.98) | 山の 8 小節に何も足していない | 山の 8 小節だけブリップのアルペジオ |
| `form_energy_curve` (山の型 3 種) | | Early を足す |
| `melody_parts_per_genre` (lead2 −38 dB) | 短いブリップで小さい | lead2 0.24 |
| `sound_chains` (keys にリバーブが無い、リバーブ 8 本) | ブレイクが keys のリバーブを動かす | keys にリバーブ、スタブのリバーブを外す |
| `stereo_width_and_mono` (S/M −13.0 dB) | パッドを外し、キックが大きい | キックを下げ、パーカッション・オープンハットを左右に、リフのリバーブを多く |
| `lead_stands_out` (1k–5k −5.9 dB) | リフが小さい | リフの音量 0.34 → 0.46、プレゼンス +5 dB |
| 音量 (RMS −17.2〜−18.0) | 音数が少なくキックの山が大きい (リミッタで潰れて RMS が上がらない) | キック 0.5 → 0.3、`master_volume` 2.05 |

### 9.3 計測

**区別** (`genre_character_report`、`CHARACTER_SEEDS=30`)。比 = 相手との一致 / minimal-techno 内の一致 (○ は 0.8 未満):

| 次元 | minimal 内 % | peaktime と % (比) | detroit-techno と % (比) | tech-house と % (比) |
|---|---:|---:|---:|---:|
| 主題のリズムの型の素材 (共有数) | 11 | 0 (0.00) ○ | 0 (0.00) ○ | 1 (0.09) ○ |
| 主題のリズム (1 小節) | 6 | 0 (0.00) ○ | 1 (0.17) ○ | 1 (0.17) ○ |
| 主題のリズム (2 小節) | 1 | 0 (0.00) ○ | 0 (0.00) ○ | 0 (0.00) ○ |
| 主題の頭 2 拍のリズム | 17 | 3 (0.18) ○ | 10 (0.59) ○ | 1 (0.06) ○ |
| 主題の開始 | 44 | 25 (0.57) ○ | 44 (1.00) | 47 (1.07) |
| 主題の反復の構造 | 25 | 19 (0.76) ○ | 21 (0.84) | 14 (0.56) ○ |
| フレーズ末の向き | 12 | 13 (1.08) | 11 (0.92) | 12 (1.00) |
| 山と谷の交替 | 33 | 35 (1.06) | 35 (1.06) | 0 (0.00) ○ |
| 構成の骨格 | 11 | 9 (0.82) | 9 (0.82) | 0 (0.00) ○ |
| 編成の重なり: verse / build / drop / break | 94 / 90 / 95 / 73 | 78 / 75 / 70 / 84 (drop ○) | 85 / 81 / 79 / 84 | 85 / — / 68 / 43 (drop・break ○) |

いちばん近い peaktime と 0.8 倍未満の次元は 7 つ、detroit-techno と 4 つ、tech-house と 9 つ (基準は 3 つ以上)。構成は peaktime・detroit-techno と同じ漸進型の
骨組みなので比が 1 前後。

**決め手** (`minimal_techno_shape` の計測、20 曲の平均):

| | minimal-techno | peaktime | detroit-techno | tech-house |
|---|---:|---:|---:|---:|
| ドロップの小節で鳴るトラックの数 | **9.6** | 13.9 | 11.7 | 11.3 |
| 1 小節あたりの発音数 (全トラック) | **31.6** | 49.8 | 45.5 | 41.3 |
| 和音 (chords・pad) の 1 発の音の数 (ピッチクラス) | **1.91** | 3.00 | 4.49 | 3.00 |
| 山と谷の編成の差 (ドロップ − ヴァース・ブレイクのトラックの数) | **3.4** | 6.3 | 4.9 | 4.9 |

**音色の偏り** (`preset_census`、50 曲): lead 36 %・chords 50 %・perc 44 %、ほかの曲ごとの値は 50 % 以下。固定は arp (`fm_bell`。山の 8 小節だけ)・
lead2 (`techno_pluck`。最後のドロップの薄い重ね)・vox (`techno_vox`。ビルドのロングトーン)・bass (`techno_bass`、値は曲ごと)・pad (`techno_drone`)。

**音量** (`minimal_techno_loudness`、seed 1〜12): RMS −16.6〜−15.5 dBFS、peak −1.0 dBFS、モノラル化 −0.31〜−0.66 dB、ばらつき 1.04 dB。`master_volume` 2.05。
9.6 の後 (seed 1〜12): RMS −15.74〜−14.84 dBFS、モノラル化 −0.29〜−0.66 dB (`master_volume` 2.3)。
`master_highs` (4–22k −11.4 / −11.9 / −12.0 dB)・`stereo_width_and_mono`・`lead_stands_out`・`break_build_kick_fade`・`chain_types_sane`・`step_lfo_loudness` も通る。

**繋ぎ**: `mix` (minimal-techno seed 3 → peaktime seed 3、その逆) の `long_mix --excerpt 8`: NaN 0・拍ずれ 0.00 ms・最長無音 0 (127.5 BPM に歩み寄り、伸縮 ±0.4 %)。
`play --device null --stop-after 3 --genre minimal-techno,peaktime`: 5 曲 (minimal-techno 2・peaktime 3。繋ぎは filter_sweep・roll・long_mix) で underrun 0・xrun 0。

### 9.4 聴きどころ

- seed 1 (125 BPM、F ドリア、3:50): 41 小節のドロップ 1 (リフのカットオフが 1000 → 2600 Hz で開く)、65 小節の 8 小節のビルド → 73・89 小節のダブルドロップ。
- seed 2 (127 BPM、F# ミクソリディア、3:16): 25 小節からの 16 小節のヴァース (キックを残す谷) → 41 小節のドロップ。山と谷の差の小ささ。
- seed 3 (128 BPM、A ミクソリディア、3:15): 33 小節のドロップ 1、65 小節のビルド → 73 小節のドロップ 2 (ステップ型 LFO の刻み)。

### 9.5 残り (次に直すなら)

- `melody_quality` の 2 度の割合・リズムの種類のために、主題は 1 小節 3〜5 発にした。本来のミニマルの「2〜3 音」より少し多い。
- 構成の骨格・山と谷の交替は peaktime と同じ漸進型なので比が 1 前後。分ける次元は主題のリズムと編成の量 (トラックの数・発音数)。

### 9.6 曲ごとの音量 (2026-12-16、docs/loudness_sweep.md 1 章)

seed 1〜12・101〜130 で下限割れ (117 が −17.08 dBFS)。全体が下限寄りで (平均 −16.1)、小さい 3 曲 (117・124・126) はどれもキットの変種 2 の
キック (共通の `drum_var` で減衰 0.85 倍。8 分以内で切れるキックをさらに短く) だった。変種 2 のキックはソロの寄与が 0.8 dB 小さく、
変種 2 の曲は平均 0.5 dB 小さい。キーとキックの音程・テンポ・リフの音色・ブレイクの長さは関係が薄い (どれも ±0.4 dB 以内)。

直し: `finish` で変種 2 のキックを 1.1 倍 (音量のオートメーションも)、`master_volume` 2.05 → 2.3。

| | RMS (42 曲) | ばらつき | peak の最小 | モノラル化の最小 | seed 1〜12・117 のばらつき |
|---|---|---:|---:|---:|---:|
| 前 | −17.08 (117)〜−15.38 (127) | 1.70 | −1.00 | −0.83 | 1.56 |
| 後 | −16.17 (117)〜−14.62 (127) | 1.55 | −1.00 | −0.82 | 1.33 |

`minimal_techno_loudness` に seed 117 を足した (基準のばらつき 1.5 dB 以内はそのまま)。聴こえ方: 全体が 0.8 dB ほど大きい (リミッタで
少し強く潰れる)。変種 2 の曲はキックがさらに 0.8 dB 大きい。確かめる曲: seed 117 (C 短調) の 33 小節のドロップ 1。

## 10. 本場との照合 (2026-12-16)

ユーザーの指摘「本場の曲を聴き直すとジャンルに沿っていないものが多い。雰囲気でなく作り方を調べて、憶測で組まない」を受け、
tech-house (10 章)・hard-techno (10 章) と同じ手順で、制作の解説を調べ (10.1)、いまの出力を数え (10.2)、差を直した (10.3)。

### 10.1 調査の要点

制作の解説・製作者の話・百科事典・パックの説明 (全文を読んだもの 18 件、ほかは検索の抜粋)。[MT17] (BeatKey) は生成記事らしい
(宣伝の繰り返し・残った書式・キックの減衰の数値が 2 通り・節の長さの合計が自分で書いた曲の長さと合わない) ので信頼度を下げた。
[MT16] はパックの宣伝。[MT7] (dub techno) は 145 BPM の作例で、ほかと条件が違う。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 125〜130 | [MT1] [MT5] [MT16] (126〜128) [MT8] (129) |
| 要素の数 | 極端に少ない (「キック・ハット・シンセ 1 つ」「1〜2 つの楽器」「1 つ、多くても 2 つの考え」) | [MT3] [MT4] [MT12] |
| 旋律 | ほぼ無い (「旋律より反復とリズム」) | [MT1] [MT4] |
| キック | 4 つ打ち。音程を合わせ、ベースの代わりにもなる | 4 つ打ち [MT5] [MT6] [MT7] [MT8]、音程 [MT3] [MT15] |
| キックの性格 | 深い / 柔らかい / 909・808 系 (「短くクリック強め」は [MT17] だけ) | [MT5] (サブの効いた低域) [MT6] (深い) [MT8] (柔らかく暖かい) [MT4] (909) |
| ハット | 裏の 8 分 | [MT5] [MT6] [MT7] [MT17] |
| クラップ | 2・4 拍 | [MT5] [MT6] |
| スウィング | 55〜70 % (50 % がストレート) | [MT5] [MT6] (どちらも Attack。DAW の数え方は不明) |
| 小さな変化 | 個々の打楽器のエンベロープ・フィルタ・FX を動かす、格子から少しずらす | [MT3] [MT4] [MT5] |
| ベース | キックの間 (裏) に置く。1〜3 音 | 裏 [MT8] [MT15]、音 [MT8] (1 音) [MT4] (2〜3 音) |
| ディレイ | リズムに使う (付点 8 分のダブ・エコー、ウェット 4〜5 割) | [MT4] [MT8] [MT7] |
| 展開 | フィルタのカットオフ / レゾナンスのゆっくりした上昇、要素の出し入れ。「何も変わっていないように聞こえる」小さな変化 | [MT3] [MT4] [MT9] [MT12] |
| 構成 | 本当のブレイクも「ドロップ」と呼べるものも無い (Minimal Nation の型) | [MT4]、Future Music (抜粋) |
| 曲の長さ | 1 つのループで 4〜10 分以上 | [MT4] [MT8] [MT11] [MT12] [MT13] |
| 調 | 短調 (弱い一致) | [MT7] [MT8] |

**1 つの出典だけの点**: リフは 1 小節・3 音・長さと強さを変えない [MT4]。1 和音のスタブ (あってもよい) [MT4]。4/16 と 5/16 のループを
重ねるポリメータ [MT10] (ミニマルは例の 1 つ)。Plastikman の 9 本の 16 段のシーケンスと 5 音・12 音の循環 [MT11]。FX を 8・16 小節ごとに
入り切り [MT11]。2 つのモチーフを 8 小節ごとに交互に・付点 8 分のディレイで旋律を作る [MT8]。キックとベースのサイドチェイン [MT15]。
ミニマルテクノは深い低音でなく中域 [MT1]。Hawtin の 909 のシャッフルは弱め (「3」) [MT11]。

**食い違い**: ブレイクとドロップ — 無い [MT4] / EDM 風のブレイクとドロップ [MT17] (生成記事らしい)。キック — 深い・柔らかい
[MT5] [MT6] [MT8] / 短くクリック [MT17]。和音 — 1 発のスタブまで [MT1] [MT4] / 4 和音の進行 (Villalobos「Dexter」) [MT8]。
空間 — ほぼ FX 無し (Robert Hood) [MT4] [MT9] / ディレイとリバーブが中心 (Plastikman) [MT11] (サブスタイルの差)。

**未確認**: ベースの繰り返しの長さ、確率で鳴らす打楽器、1 和音のドローン、イントロの小節数 (32〜64 小節は抜粋だけ)、
近いジャンル (detroit-techno・deep-house・peak-time) との制作上の差を数値で書いた資料、ドイツ系 (ベルリン / ケルン) の差 (抜粋だけ)。

### 10.2 いまの出力との差 (30 曲、ドロップはフェイクを除く。`minimal_techno_source` の `--nocapture`)

「前」は直す前の minimal_techno.rs を同じ検査で数えた値。

| 指標 | 本場 (10.1) | 前 | **後** | tech-house | detroit-techno | deep-house | peak-time |
|---|---|---:|---:|---:|---:|---:|---:|
| 前半 8 小節に主題の無いドロップ | (旋律はほぼ無い) | 0/76 | **37/76** | 48/96 | 0/73 | 0/83 | 0/80 |
| ドロップの上モノの主役の音程の種類 | ほぼ旋律無し | 5.6 | **1.0** | 2.4 | 6.5 | 6.3 | 5.7 |
| 同、繰り返しの長さ (小節) | 1 つのループ | 15.5 | **1.0** | 2.0 | 15.5 | 15.2 | 15.4 |
| 同、音数 / 小節 | (1 小節 3 音 [MT4]) | 3.40 | 3.50 | 2.67 | 4.03 | 2.87 | 3.59 |
| ドロップで鳴るトラック / 小節 | 少ない | 9.6 | 10.1 | 12.6 | 11.7 | 12.8 | 13.9 |
| ドロップの発音 / 小節 (全トラック) | 少ない | 39.9 | 41.9 | 62.0 | 71.0 | 56.9 | 80.6 |
| ベースの音数 / 小節・1 小節の音程 | 1〜3 音 | 6.20・1.04 | 同じ | 5.89・1.06 | 7.69・1.05 | 5.13・1.34 | 8.95・1.81 |
| ベースのうちキックと同じ拍・8 分の裏 | キックの間 | 0.18・0.41 | 同じ | 0.52・0.17 | 0.08・0.50 | 0.30・0.51 | 0.05・0.50 |
| ベースの繰り返し (ドロップ、小節) | 未確認 | 9.3 | 9.3 | 9.7 | 9.9 | 12.6 | 11.2 |
| ハット / クラップ / パーカッション / スタブ (発音 / 小節) | 裏の 8 分・2 と 4 | 9.2 / 2.67 / 3.4 / 0.78 | 同じ | 13.1 / 2.67 / 18.7 / 1.06 | 13.1 / 2.67 / 12.5 / 2.27 | 13.1 / 2.67 / 14.9 / 2.20 | 13.2 / 2.67 / 12.5 / 2.88 |
| 裏のオープンハット | ある | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| ブレイク (個 / 曲) | ほぼ無い | 0.1 | 0.1 | 1.1 | 0.4 | 1.1 | 0.4 |
| 最初のドロップまで (小節) | 長い (未確認) | 34.1 | 34.1 | 32.8 | 34.9 | 31.7 | 34.9 |
| 最長の山 (小節) | — | 20.8 | 20.8 | 25.6 | 18.7 | 17.1 | 21.3 |
| フィルタのオートメーション / 8 小節 | 展開の主 | 1.79 | **1.96** | 0.68 | 1.38 | 0.78 | 1.46 |
| 曲の長さ (秒) | 4〜10 分以上 | 221 | 221 | 224 | 218 | 215 | 225 |
| 旋法 | 短調 | 短調 14・ドリア 10・ミクソ 6 | 同じ | 短調 15・ドリア 13・ミクソ 2 | 短調 9・ドリア 11・長調 10 | 短調 14・ドリア 12・長調 4 | 短調 17・ドリア 9・ミクソ 2・フリギア 2 |

(「主役」は直した後の minimal-techno はループ `stab_loop`、tech-house はフック `stab_loop`、ほかは主題 `lead`。スウィングは 50〜53 % (4 章)。)

外れの大きい順: ① **ドロップの主役が 16 小節の主題** (音程 5.6 種・繰り返し無し) で、detroit-techno・deep-house・peak-time と同じ作り。
本場は「旋律はほぼ無く、1 つのループの反復」。② 曲の長さ (本場は 4〜10 分以上) は仕様 (2:00〜5:00) の外。③ キックの性格 (本場は深い 909 系、
いまは短くクリック強め)。④ スウィング (本場の数値は 55〜70 %、いまは 50〜53 %)。要素の少なさ・裏のハット・2 と 4 のクラップ・キックの間の
ベース・ブレイクの少なさ・フィルタの動き・ディレイは本場どおり。

### 10.3 直した点

- **ドロップの主役を 1 小節の短いループに** (`drop_loop`、`Hooks::mixed`、新しいトラック `stab_loop`): ドロップ (フェイクを除く) の全小節に、
  曲ごとに 1 小節の型 4 種 (`LOOP`: 裏の 16 分 3 打 / 付点 8 分の間隔の食い / 8 分の裏 2 打と 16 分の食い / 前半の 2 打と後半の高い 1 打) から
  1 つ選んで、**主音とオクターブだけ** (1 小節に 3〜4 音の 16 分の短い音、拍の頭を避けてキックの間) で繰り返す ([MT4] の「1 小節・3 音」)。
  音色は主題 (`lead`) と同じ (FM のブリップ / saw のブリップ / パーカッシブなスタブ)、付点 8 分のディレイで飛ばす (1 小節のループに 3/16 の
  ずれが乗る)。リバーブは付けない。乱数は新しい系列 `minimal-techno-loop`。tech-house のフック (2 小節・1・5・7・8 度・4〜6 音) とは
  長さと音程で分かれる。
  - **ループのカットオフの遅い動き** (`mixed`): ドロップの間に 900 → 2600 Hz で開く。ステップ型 LFO (`STEP`) の候補にループを足した
    (候補の先頭。曲の 5 割で、ループと主題のどちらか / 両方にカットオフ・レゾナンスの刻み)。
  - 聴こえ方: ドロップの頭は、キック・ハット・ベースの上で、主音だけの短いブリップの 1 小節のループがディレイを伴って繰り返し、フィルタが
    少しずつ開いていく。旋律らしい旋律は後から来る。
- **主題は後から足す**: 最後でなく、すぐ後にドロップが続かないドロップ (76 のうち 37) では、主題を前半 8 小節から外し (後半から足す)、
  オクターブ上の重ね `lead2` を外した。最後のドロップ (とダブルドロップ) は頭からループと主題が揃う。主題はビルド・ブレイク・イントロの予告には残る。
- 検査 `minimal_techno_source` (30 曲、同じ指標で tech-house・detroit-techno・deep-house・peak-time も): 前半に主題の無いドロップが 4 割以上
  (detroit-techno・deep-house・peak-time は 2 割未満)、主役の音程 1.5 種以下で tech-house より少なくほかの 1/3 以下、繰り返し 1 小節以下で
  tech-house の半分以下・ほかの 1/8 以下、ドロップのトラックの数と発音がどれよりも少ない、ベースのキックと同じ拍が 3 割未満・1 小節の音程
  1.2 種以下、ブレイク 0.3 個 / 曲以下で tech-house より少ない、裏のオープンハットがドロップの全小節。
- `src/ui.rs` の説明文の「短いクリックやブリップのリフ」を「主音だけの 1 小節の短いループ」に。
- 音量 (直した後、`minimal_techno_loudness`、seed 1〜12 と 117。LAN のコンテナ): RMS −16.2〜−14.9 dBFS、peak −1.0 dBFS、
  モノラル化 −0.28〜−0.60 dB、ばらつき 1.27 dB (前 1.33)。`stereo_width_and_mono` も通る。`master_volume`・変種 2 のキックの倍率は変えていない。

### 10.4 直さなかった点と理由

- **曲の長さ** (本場は 4〜10 分以上): 守る仕様 (2:00〜5:00) を優先。
- **キックの性格** (本場は深い 909 系 [MT4] [MT5] [MT6] [MT8]、いまはキット `psy` の短くクリック強めのキック): 複数の出典で一致するが、
  直前の音量の直し (9.6。変種 2 のキックの 1.1 倍・`master_volume` 2.3) がこのキックに合わせてあり、キットを替えると音量・左右の広がり・
  キックの検査をやり直すことになる。質問 1 にした。
- **スウィング** (本場の数値 55〜70 %、いまは 50〜53 %): 出典はどちらも同じ雑誌で、DAW ごとの数え方が分からない (tech-house 10.4 と同じ理由)。
  Hawtin の 909 のシャッフルは弱め ([MT11]) で、いまの弱いシャッフルと合う。質問 2。
- **ブレイク・ドロップの無い構成**: 本場の多数は「ドロップと呼べるものが無い」。構成はダンス系の共通の処理 (form.rs) の範囲で、
  ブレイクはすでに 0.1 個 / 曲、山と谷の差は 4 つの近いジャンルより小さい (`minimal_techno_shape`)。ドロップの直前の無音も 0.05 のまま。
- **ベースの音数** (ドロップで 6.2 音 / 小節): 出典の「1〜3 音」は音の高さの種類と読める (1 小節の音程 1.04 種で合う)。キックの間に置く点も
  合う (キックと同じ拍は 18 %)。
- **ポリメータ** (奇数の長さのループ): [MT10] と [MT11] の 2 件だが、[MT10] は手法の記事でミニマルは例の 1 つ、[MT11] は 1 人の作り方。
  付点 8 分のディレイが 1 小節のループに 3/16 のずれを作る程度にとどめた。質問 3。
- **旋法** (ミクソリディア 2 割): 出典は「短調」が弱く一致するだけ。作った時の仕様 (new_genres.md N3.15) のまま。質問 4。
- **パッド**: ドロップには置かない形のまま (作った時から)。`stab_loop` に幅 (Width 1.6) を付けた。

### 10.5 仮に決めた点

- ループの型 4 種のリズムと音数 (1 小節に 3〜4 音)・度数 (主音とオクターブだけ): 出典は「1 小節・3 音」[MT4] と「旋律はほぼ無い」まで。
  **具体のリズムとオクターブの使い方は憶測**。
- 主題を後半 8 小節から足すこと・どのドロップで減らすか: tech-house・hard-techno と同じ規則 (共通の検査 `melody_quality` のため)。
  本場の「要素の出し入れ」[MT3] [MT9] からの推論で、**8 小節という単位は憶測**。
- ループのカットオフ 900 → 2600 Hz: 主題の動き (1000 → 2600 Hz) に合わせた値。試聴していない。

### 10.6 共通の検査で当たったもの

- 共通の検査には当たっていない (描画の検査 (minimal-techno の 40 本) と、作曲だけの全テストのうち下の 1 本を除くすべて)。
- **tech-house の `tech_house_source` が落ちる** (前半に主題の無いドロップ・主役の音程・繰り返しの 3 点): この検査は minimal-techno を
  「16 小節の主題が主役の隣のジャンル」として比べる相手にしていて、minimal-techno がループを主役にすると前提が崩れる。担当の範囲外の
  ファイルなので触っていない。直すなら、その 3 点の比べる相手から minimal-techno を外す (deep-house・future-house だけと比べる) 形。
- 譜面のダイジェスト: minimal-techno だけが変わる (ループの追加・主題の前半の削除・ステップ型 LFO の候補)。

### 10.7 ユーザーへの質問の案

1. キックはいま「短く乾いたクリック強め」です。本場の解説の多くは「深い・柔らかい 909 系」と書いています。909 系の深いキックに替えますか
   (音量の直しをやり直す変更になります)。
2. ハットのスウィングはいま弱め (50〜53 %) です。解説の数値 (55〜70 %) に合わせてもっと跳ねさせますか。
3. ドロップのループは 1 小節の主音だけの型にしました。3/16・5/16 のような奇数の長さのループを重ねて、拍とずれていく感じを足しますか。
4. 旋法はいま短調 5 割・ドリア 3 割・ミクソリディア 2 割です。明るめのミクソリディアを残しますか、短調系だけにしますか。
5. 最後でないドロップは、頭 8 小節をループだけにして主題を後半から足しました。主題をそのドロップから丸ごと外す方が本場に近いと感じますか
   (外すと共通の旋律の検査に当たるので、別の形を探すことになります)。

### 10.8 出典

- [MT1] Wikipedia: Minimal techno https://en.wikipedia.org/wiki/Minimal_techno
- [MT2] Wikipedia: Microhouse https://en.wikipedia.org/wiki/Microhouse
- [MT3] MusicRadar: Keep it simple stupid — 7 stripped back minimal house and techno production tips https://www.musicradar.com/how-to/keep-it-simple-stupid-7-stripped-back-minimal-house-and-techno-production-tips (製品の宣伝を含む)
- [MT4] MusicRadar: Less is more — the beginner's guide to minimal dance music https://musicradar.com/how-to/less-is-more-the-beginners-guide-to-minimal-dance-music
- [MT5] Attack Magazine: Sub Zero Minimal Techno (Beat Dissected) https://www.attackmagazine.com/technique/beat-dissected/sub-zero-minimal-techno/ (譜例の画像は読めていない)
- [MT6] Attack Magazine: Minimal House (Beat Dissected) https://www.attackmagazine.com/technique/beat-dissected/minimal-house/
- [MT7] Attack Magazine: Basic Channel style dub techno (Beat Dissected) https://www.attackmagazine.com/technique/beat-dissected/basic-channel-style-dub-techno/ (145 BPM の作例)
- [MT8] Attack Magazine: The Breakdown — Ricardo Villalobos "Dexter" https://www.attackmagazine.com/technique/the-breakdown/ricardo-villalobos-dexter/
- [MT9] Red Bull Music Academy: The Making of Minimal Nation https://daily.redbullmusicacademy.com/2019/05/robert-hood-minimal-nation-track-by-track
- [MT10] Ableton Making Music: Asynchronous or Polyrhythmic Loops https://makingmusic.ableton.com/asynchronous-or-polyrhythmic-loops
- [MT11] Sound On Sound: Classic Tracks — Plastikman "Consumed" https://www.soundonsound.com/techniques/classic-tracks-plastikman-consumed
- [MT12] MusicRadar: Pioneers — Ricardo Villalobos https://musicradar.com/news/pioneers-ricardo-villalobos
- [MT13] Bandcamp Daily: Exploring Microhouse https://daily.bandcamp.com/lists/microhouse-guide
- [MT14] MusicRadar: 14 essential minimal house tips https://www.musicradar.com/tuition/tech/14-essential-minimal-house-tips-149824 (プラグインの話が主)
- [MT15] MusicRadar: How to create a minimal kick/bass pattern https://musicradar.com/how-to/how-to-create-a-minimal-kickbass-pattern-in-your-daw
- [MT16] Loopmasters: Minimal Techno (パック) https://www.loopmasters.com/genres/52-Minimal-Techno/products/6529-Minimal-Techno (宣伝)
- [MT17] BeatKey: How to Make Minimal Techno https://beatkey.pages.dev/how-to-make-minimal-techno-music (生成記事らしい)
- [MT18] Wikipedia: Tech house https://en.wikipedia.org/wiki/Tech_house (出典の要求の付いた記事)
- 抜粋だけ: Future Music (Minimal Nation) https://www.pressreader.com/australia/future-music-9629/20200630/283231625332768 、
  RBMA の Robert Hood の話 https://daily.redbullmusicacademy.com/2014/03/robert-hood-interview

## 11. 出典 (作った時)

- docs/new_genres.md N10 の [W13] (125〜130 BPM、旋律より反復とリズム、深い低音より中域)・[M7] (1 つのループを長く保つ、カットオフ / レゾナンスのゆっくりした
  オートメーションが展開の主、ディレイをリズムに使う)。
