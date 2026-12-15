# Acid Techno (`acid-techno`) の作曲ルール

docs/new_genres.md N3.4・N4.2・N5 #7 の案を出発点に、実装の値で直したもの (2026-12-15)。

- 実装: `crates/compose/src/compose/genre/acid_techno.rs` (`seed_salt`: 18、別名 `acidtechno`、系統 `Group::Techno`)
- 共通の部品 (このジャンルで作った): `crates/compose/src/compose/sound/acid.rs` (303 のアシッドライン)、`crates/compose/src/compose/sound/step.rs` (ステップ型 LFO の作曲側)
- テストと基準: `crates/compose/src/compose/tests/genre/acid_techno.rs`、曲全体を描画するテストは `tests/render/genre/acid_techno.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/acid-techno.txt`
- 土台: peaktime.rs (漸進型の構成・`tracks` で全トラックを作る形・テクノのキット)。和声・主題の型は tech_house.rs の値 (共通の検査を例外なしで通る形)

## 1. テンポ・拍子・キー

- 130〜138 BPM (中央 134)、4/4。peaktime (124〜132)・bigroom・uplifting (134〜)・psytrance (136〜)・melodicdubstep (136〜) と ±3 BPM で重なり、
  重ねる繋ぎの相手になる。出典で数値は確かめていない (new_genres.md N9)。
- 案は 130〜140。上端 140 では chiptune (140〜160) の下端と重なり、連続再生 (ibgm-player の `tempo_follows_genre`、600 曲・seed 11) で chiptune が
  一様の 1.53 倍 (基準 1.4 倍以下) に寄った。chiptune は main でも seed 9〜18 の平均 1.30 倍 (seed 18 は 1.70 で main でも基準外) の寄りやすいジャンルで、
  上端 140 で平均 1.37 倍、138 で 1.33 倍 (seed 11 は 1.38)。138 にした。
- スケール: 短調 0.5・フリギア 0.3・ドリア 0.2 (短調系 10 割)。暗いジャンルの例外 (peaktime と同じ) で `LIMITS.minor_max` 1.0。
- 明るさの設定: リディア・長調・ミクソリディア・ドリア・短調・フリギア (リディアが無いと「明るい」と「とても明るい」が分かれない。electro-house と同じ)。
- 転調しない (`Lift::Never`)。

## 2. 曲構成

- `Family::Dance`、構成の型 progressive。山 2〜3 つ (Two 0.4・Three 0.3・Rising 0.15・Epic 0.15)、谷はキックを残すヴァースが主
  (Groove16 0.5・Groove8 0.3・Br8 0.2。ブレイクは短く少ない)。ビルド 16 小節 0.4、ダブルドロップ 0.3、ドロップ直前の無音 0.1。
- イントロはフィルタを開く入り (FilterOpen 0.4) とドラムから積む入り (0.35)、アウトロはフィルタを閉じる型 (0.35) が多い。
- 展開は 303 のカットオフの掃引と、2 本目の 303 の出入りで進む (7 章)。

## 3. コード進行

- 1 和音のペダルが主 (`1 | 1 | 1 | 1`)、時々 VII・iv・VI へ (各和音 2 小節以上)。フリギアは 1 → ♭2 の往復。
- 彩りは少し (`hook_colors` 0.25、ドリアの IV・借用の iv・副次ドミナント): 共通の検査 (`harmony_variety_and_clashes` の彩り 3 種) を例外なしで満たすため。
- ビルドの型は tonic pedal・hold・drop loop・short loop・accel (subdominant hold はリディアの IV が減三和音になるので使わない)。

## 4. ドラム

- キット `techno` (909 寄りの硬く短いキック。主音に合わせて音程 `KickTune::Root`)、2・4 拍のクラップ、ドロップは 16 分のハット・裏のオープンハット、
  パーカッションは 8 分のライド (909 のライド)・低いリム・短い低いタム (peaktime と同じ型)。キックを少し大きく、ハットを明るく (`drum_mix`)。
- ストレート (スウィング無し)。ゴーストキック (パッドのポンプ) あり。ランブルは使わない (peaktime との差)。

## 5. ベースライン

- 低域は薄いサブ (`techno_bass` をローパス 180 Hz、音量 0.26)。303 が中高域の主役なので、低域を支えるだけ。
- 型: KBB (`bass_psy_prog`)・裏の「ン・タタ」(`bass_off16`)・16 分の裏のギャロップ (`bass_gallop16`)・テクノのローリング。peaktime と同じ型の組
  (techno・off・off16) にすると `bass_pattern_distribution` で分布が近すぎた (0.17、基準 0.3) ので入れ替えた。

## 6. メロディ / リード

- **主題はリフを 303 で弾く** (`lead` = 303、N6 問 2 の「リフとして置く」・問 5 の「303 が主役のリード」)。型 `ACID`: 16 分の頭・裏の混ざった 1 小節の型
  (音数 4〜7)、音域は主音の 1 つ下からオクターブ上 (`lo` −2・`hi` 7、オクターブの跳躍 0.15)、2 小節単位。拍の頭の 8 分以上の音を 1 つは入れる。
- **アクセント**: 編曲の後 (`Hooks::mixed`) に主題の clip の音へ `sound::acid::articulate` (拍の頭 45 %・ほか 30 % をベロシティ 122、残りは 86)。
  ベロシティ → カットオフ (2 オクターブ / ベロシティ 1.0) でアクセントの音だけ開いて強くなる。ハモリ・ロールの clip は元の強さのまま。
- **主旋律のトラックは 2 声**: 共通の `lead_harmony` は「ハモリのある曲 78 % 以上」を全ジャンルの合計で見る (このジャンルを足す前は 68 / 85 で、モノにすると
  68 / 90 で落ちた)。2 声ではモノのグライドが効かないので、**主題にはスライドを付けず、スライドは 2 本目の 303 (モノ) が受け持つ** (7 章)。
- 鍵盤 (ブレイクの主題・予告) は `techno_keys` (カットオフ 0.85 倍)、最後のドロップのオクターブ上の重ねは `techno_pluck` / `techno_fm_pluck`。

## 7. 音色・編成

### 7.1 303 (共通の部品 `sound::acid`)

| 関数・値 | 中身 |
|---|---|
| `acid::pattern(rng, &Line, bars)` | 16 分 × 16 × `bars` のパターンの文字列 (follow: root の度数)。拍の頭は確率 1.3 倍で音を置き、1 拍目の頭は必ず根音。アクセント `@122`・ほか `@86`、次の段に違う高さの音があれば確率でスライド `~` (同じ高さは滑らせない: タイで 1 音に繋がるため) |
| `acid::Line` | 度数の重み・音の密度・アクセントとスライドの確率。`acid::TECHNO` = 根音 3・オクターブ上 2・5 度・下の 7 度・3 度・10 度・4 度、密度 0.62、アクセント 0.3、スライド 0.5 |
| `acid::articulate(seq, rng, accent)` | 既にある旋律の clip にアクセントだけ付ける (位置・高さ・長さは変えない) |
| `acid::synth(&Voice)` | 303 の音色 (`techno_acid` が土台): 波形 (saw / square)・声数・グライド・カットオフ・レゾナンス・フィルタのエンベロープと減衰・アクセントの深さ (velocity → cutoff) |
| `acid::ACCENT_VEL`・`PLAIN_VEL` | 122・86 (`melody::REPEAT_VEL` に無い値) |

- **主役の 303 (`lead`)**: 波形 saw 2/3・square 1/3、レゾナンス 0.78〜0.88、カットオフ 500 Hz・エンベロープ +3 oct (0.2 秒)、2 声。チェーン: EQ (hp 120) →
  `drive` (3.0〜4.5、mix 0.55) → EQ (lp 7 kHz、1.8 kHz +1.5) → サイドチェイン → 3/16 か 8 分のディレイ → 薄いホール。曲ごとの値は専用の乱数 `preset:acid-techno`。
- **2 本目の 303 (`arp`)**: `acid::pattern` で曲ごとに作る 2 小節の 16 分のパターン (clip `acid_line`、専用の乱数 `acid-line`)。モノ・グライド 50 ms
  (スライドはタイのレガート)、レゾナンス 0.8、軽い歪み (2.0)、左右に振る (Notepan)、follow: root で 1 オクターブ上の帯域。ヴァースの後半・ビルド・ドロップで鳴る。
- **acid house が借りる方法**: ベースのトラックの音色を `acid::synth(&Voice { voices: 1, glide: 0.06, reso: 0.7 前後, cutoff 低め, .. })`、パターンを
  `b.notes("acid_bass", &acid::pattern(&mut Rng::new(p.seed, "acid-line"), &HOUSE, 2))` で登録し、`rhythm.bass` (と sparse・dense) に `"acid_bass"` を
  書く (ジャンルのファイルに `Line` の値 `HOUSE` を足す: 度数を低め・密度を下げ・スライドを多めに)。歪みはチェーンで弱く。ステップ型 LFO は `sound::step::apply`。
  確かめていない点: `rhythm.bass` の名前は `BASS` の表に無いので、4 小節の終わりのアプローチノート (`put_bass` の fill) とセットアップの簡素版が付かない。

### 7.2 カットオフの掃引とステップ型 LFO (共通の部品 `sound::step`)

- `step::values(rng)`: 段の値の型を 1 つ引く (4 分の頭を強く / 8 分の裏を強く / 3+3+2 / 3 段の周期 (4 分とずれる) / 乱数の段)。
- `step::apply(&mut SynthParams, rng, cutoff, reso)`: 16 分 (`step.rate` 0.25)・glide 0.15 の段と、`step` → カットオフ (オクターブ)・レゾナンスの `mods` を
  **末尾に足す** (プリセットの velocity → cutoff は残る)。返り値の番号で `mods.<i>.depth` を動かす。乱数は呼ぶ側の専用の系列 (`step:lead`・`step:arp`)。
- このジャンルの深さ: カットオフ 1.2 oct・レゾナンス 0.15 を、カットオフの値に合わせて 0.2〜1 倍 (300 Hz で 0.2 倍、2.4 kHz 以上で 1 倍)。掃引と同じ区間に
  `mods.<i>.depth` のランプを書く (`acid_sweep`・`acid_hold`)。閉じた区間で刻みだけが目立たない。曲全体に掛ける (N7 #8 の既定)。
- 主役の 303 の掃引 (`Hooks::mixed`): ドロップ 500 → 2200 Hz、最後のドロップ 700 → 3200 Hz、ビルド 350 → 1800 Hz、ほかのセクションは 450 Hz で固定。
  2 本目の 303: ヴァースの後半 300 → 1000 Hz、ビルド 400 → 2600 Hz、ドロップ 600 → 2200 Hz。

### 7.3 ほか

- 和音: ほぼ無い。スタブ (`techno_stab` / `techno_perc_stab`) は 2 小節に 1 発の型 `acid_stab` (アウトロ) と、ドロップの山の頭の 1 発 (`chord_hit`) だけ。
  `backing` は使わない。パッド (`techno_drone` / `techno_pulse_drone`、幅 1.5) は広がりのために残す。
- プリセット・キット・音源の WASM は足していない (crates/core は触っていない)。

## 8. 単調さ回避

- 曲ごと: BPM、スケール、2 本目の 303 のパターン (度数・アクセント・スライド)、ステップ型 LFO の段の型 (2 本の 303 で別々)、主役の 303 の波形・レゾナンス・
  歪みの量、ディレイの長さ、ベースの型、パッド・スタブ・重ねの音色、構成。
- 主役と 2 本目の 303 の音源は固定 (`preset_census` で `lead`・`arp` の `techno_acid` が 100 %)。ジャンルの顔のパートなので固定にした (値は曲ごとに揺れる)。

## 9. 検証と実測

(2026-12-15、main a69e5a7 + この枝、Apple M4)

### 9.1 検査

- 作曲だけ: `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render` (共通の検査すべてと
  `acid_techno_shape`・`acid_pattern_parses`)。描画: `IBGM_GENRES=acid-techno ... tests::render` (`acid_techno_loudness` と共通の描画の検査)。
- `acid_techno_shape` (20 曲): 130〜138 BPM、2:00〜5:00、転調しない。`lead` は `techno_acid` (レゾナンス 0.75 以上・step の変調 2 本) + `drive`、`arp` はモノ
  (glide あり) の `techno_acid`。主旋律の音のアクセント 2 割以上、2 本目の 303 のスライド 1 割以上、主旋律のカットオフの掃引が 600 Hz 以下から 2 kHz 以上。
  同じ seed の peaktime より和音 (chords・pad) の発音が 0.7 倍以下。実測 (20 曲の平均): アクセント 0.30・スライド 0.2 前後・和音 1.00 / 小節 (peaktime 2.71)。
- `acid_techno_loudness` (seed 1〜12): RMS −15.7〜−14.6 dBFS、peak −1.0、モノラル化 −0.23〜−0.55 dB、ばらつき 1.16 dB (`master_volume` 1.2)。
- `acid_pattern_parses` (sound/acid.rs): パターンが読める記法・長さちょうど・頭が根音・同じ高さを滑らせない。

### 9.2 共通の検査で直したこと (どれも例外を足さずにジャンルの値で)

| 落ちた検査 | 原因 | 直し方 |
|---|---|---|
| `lead_harmony` (ハモリのある曲 68 / 90) | モノの 303 ではハモリが付かない | 主旋律を 2 声。スライドは 2 本目の 303 へ |
| 同 (音量の跳ね 4 dB) | ハモリの clip にもアクセントを付けた | ハモリ・ロールの clip は対象外 |
| `build_roll` | ビルドに主旋律のロールが無い | `build_lead: true` |
| `build_progressions` (型 4 種・根音の列 15) | 進行とビルドの型が少ない | 短調の進行 6 つ、ビルドの型 5 つ |
| `mood_levels_keep_limits` (明るい / とても明るいの重なり 0.51、リディアの減三和音) | 明るさの設定のスケール | リディアを足し、subdominant hold を外す |
| `melody_parts_per_genre` | keys・lead2・vox が peaktime と同じ音源、lead2 が小さい | 値を変え、lead2 を 0.18 |
| `bass_pattern_distribution` (peaktime と 0.17) | ベースの型が同じ | 5 章の型に |
| アウトロで panic | `rhythm.chords` を `""` にした (アウトロが鳴らす) | 2 小節に 1 発の型 `acid_stab` |

### 9.3 計測

**区別** (`genre_character_report`、`CHARACTER_SEEDS=30`。この 9.3 の区別・音の計測・偏りは上端 140 BPM のときのもので、138 に下げた後は測り直していない): いちばん近い既存ジャンルは peaktime (系統・構成・キット・テンポ)。

| 次元 | acid-techno 内 % | peaktime と % | 比 | 0.8 未満 |
|---|---:|---:|---:|---|
| 主題のリズムの型の素材の共有数 | 9 | 0 | 0.00 | ○ |
| 主題のリズム (1 小節) | 7 | 0 | 0.00 | ○ |
| 主題のリズム (2 小節) | 1 | 0 | 0.00 | ○ |
| 主題の頭 2 拍のリズム | 10 | 0 | 0.00 | ○ |
| 主題の開始 | 52 | 17 | 0.33 | ○ |
| フレーズ末の向き | 24 | 15 | 0.63 | ○ |
| 構成の骨格 | 18 | 12 | 0.67 | ○ |
| 編成の重なり: verse | 96 | 70 | 0.73 | ○ |
| 編成の重なり: build | 90 | 73 | 0.81 | |
| 編成の重なり: drop | 96 | 83 | 0.86 | |
| 山と谷の交替 | 41 | 40 | 0.98 | |
| 主題の反復の構造 | 14 | 14 | 1.00 | |
| 主題の音色トラック | 100 | 100 | 1.00 | (どちらも lead) |

0.8 倍未満の次元は 8 つ (基準は 3 つ以上)。

**決め手 (303 が主役・カットオフの掃引)** (`genre_sound_report`、`GS_SEEDS=10`・`GS_MIX=3`。単体の RMS は同じフレーズのソロ):

| | acid-techno | peaktime |
|---|---|---|
| 主旋律の音源 | `techno_acid` 10 / 10 | `techno_lead` 5・`techno_stab` 5 |
| 主旋律の単体の RMS | **−16.8 dBFS** | −20.5 / −26.8 dBFS |
| 主旋律の単体の帯域 <120 / 500 / 2k / 8k / > (dB) | −43 / −14 / −1 / −7 / −20 | −58 / −13 / −1 / −10 / −28 |
| 2 本目の 303 (`arp`) | `techno_acid` 10 / 10 (−33.9 dBFS) | プラック・FM・`psy_acid` (−39〜−41) |
| ドロップの帯域 500–2k / 2k–8k (3 曲) | **−3.3〜−6.3 / −9.1〜−11.4 dB** | −5.2〜−10.4 / −13.2〜−16.6 dB |
| 主旋律のカットオフのオートメーション | 350〜3200 Hz (20 曲とも) | 無し |
| アクセント / スライド | 主題の音の 3 割 / 2 本目の 303 の音の 2 割 | 無し (アシッドのベースの曲だけ型のアクセント) |

ドロップの中域 (500 Hz–2 kHz) が peaktime より 2〜4 dB、2〜8 kHz が 4〜5 dB 大きい (303 の鳴き)。

**音色の偏り** (`preset_census`、30 曲): `lead`・`arp` の `techno_acid` が 100 % (顔のパートなので固定。7 章)、`vox` (`techno_vox`) 100 %、
`keys` 71 %、`chords` 60 %、`lead2` 57 %、ほかは 50 % 以下。

**繋ぎ**: `mix` (acid-techno seed 3 → peaktime、その逆) の `long_mix --excerpt 8`: NaN 0・拍ずれ 0.00 ms。`play --device null --stop-after 3
--genre acid-techno,peaktime`: underrun 0 (5 曲を保存: acid-techno 2・peaktime 3)。

### 9.4 聴きどころ

- seed 1 (133 BPM、A マイナー、3:50): 41 小節からのドロップ 1 (主役の 303 が 500 → 2200 Hz で開く)、73 小節からの 16 小節のビルド
  (2 本目の 303 が 400 → 2600 Hz)、89 小節からの最後のドロップ (700 → 3200 Hz)。
- seed 2 (135 BPM、E マイナー、2:50): 9 小節からのヴァースの後半 (17 小節) に 2 本目の 303 が閉じたフィルタから入る。25・65 小節のドロップ。
- seed 3 (134 BPM、B マイナー、2:37): 33 小節のドロップ、49 小節の 8 小節のブレイク (303 が閉じる) → 57 小節のビルド → 65 小節のドロップ。

## 10. 出典

- docs/new_genres.md N10 の [R2] (硬いテクノのビート、重ねた 303)・[W4] (レゾナンス・カットオフ・アクセント・スライド・オクターブ)・[M1] (303 の 18 dB のフィルタ、
  12 段のパターンをずらす定番。12 段は作っていない)。
