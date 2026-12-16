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
- ドロップの主役の 303 (`acid_main`、11 章): ドロップ 350 → 2400 Hz、最後のドロップ 450 → 3000 Hz (ドロップの長さ全体で)。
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

## 11. 本場との照合 (2026-12-16)

ユーザーの指摘 (本場の曲と比べてジャンルに沿っていないものが多い。雰囲気でなく作り方を調べて直す) を受け、hard-techno の 10 章・
gabber の 11 章と同じ手順で、制作の解説・百科事典・記事・サンプルパックの説明を調べ (11.1)、いまの出力を数え (11.2)、差を直した (11.3)。

### 11.1 調査の要点

acid techno そのものの制作解説は少なく、303 の打ち込み方 (acid house と共通) の解説が中心。数字まで出典があるのは BPM とパターンの長さだけ。
BPM の表は一覧記事 (生成記事らしいものを含む) なので信頼度は低い。

複数の出典で一致した点:

| 点 | 内容 | 出典 |
|---|---|---|
| 303 のラインの作り | 16 分の段のパターン (1 小節・16 段)。アクセント・スライド・オクターブで単純な型に変化を付ける | [A1] 「accent, slide, and octave parameters」、[A3] 16 段・「a simple, repetitive pattern livened up with one or two flourishes」、[A4] 1 小節の clip・16 分、[A5] 16 段、[A6] 1 小節 |
| 型の反復 | 単純な型の繰り返し。旋律より質感 (texture) | [A3]、[A2]「Exploration of texture is preferred over melody」 |
| スライドとアクセント | 選んで置く (全部にスライド・アクセントを付けると効かない)。オクターブの跳びとスライドで「曲がる」 | [A3]「Don't overdo it」、[A7]「If every note slides, the effect loses its punch」「Too many accents can flatten the groove」、[A5] |
| 4 つ打ちとずれる長さの型 | 12 段 (や 9・11・13 段) の型を 4 つ打ちの上で回すと、型が拍に対してずれていく | [A3]「a 12-step pattern cycling over a 4/4 kick drum is a classic acid techno trick」、[A7]「odd number of steps (e.g., 9, 11, 13)」、[A8] 5 段 |
| フィルタ | レゾナンス高め・カットオフ低めから、カットオフ (とレゾナンス・減衰) をゆっくり動かし続ける | [A1] [A2]、[A3] レゾナンス 2/3 以上、[A4] 70 %、[A5]「sweep the cutoff slowly」、[A7]「continuously adjusted」 |
| 歪み | 303 を歪ませるのが定番 | [A3]「the classic choice」、[A7]、[A4] Saturator 20 dB、[A8] |
| 303 の本数 | 何本も重ねる | [A9]「layered 303s」、[A10]「acid squiggles layered」、[A11] Acperience は 3 本、[A12] Higher State は 2 本 |
| 成り立ち | acid house の 303 を硬いテクノに載せたもの | [A1] [A9] |
| BPM | 125〜135 / 130〜140 (一覧記事)。パックは 129・130・138・150 | [A13] [A14]、パック [A15] [A16] [A17] [A18] |

1 つの出典だけの点:

- 削ぎ落とした (stripped back) 音、トランスの浮遊感を切った [A10]。一方で初期の Stay Up Forever は「uplifting synths」「melodic synths」を含む [A9]。
  長いブレイク・アルペジオを使う製作者 (Choci) もいる [A10]。和音・パッドの量は**食い違い**。
- 「synthetic strings and stabs were usually minimal」(acid house) [A2]。
- ブレイクでスライドやアクセントを外して溜める [A7]。アクセントはキックの直前に置いて跳ねさせる [A7]。
- 歪みはフィルタの中で掛ける・中域に寄せて超低域と超高域を削る [A8]。
- 2 本の 303 (saw と square) を同じパートで重ねて太くする [A4]。

未確認: 303 の 1 小節の音数・音域の数値、スライドとアクセントの割合の数値、303 がベースを兼ねるか (別のサブがあるか)、構成の小節数
(イントロ・ブレイク・ドロップの長さ)、ハット・ライドの置き方、旋法、ラウドネス、hard-techno・peak-time との制作上の差を書いた資料。

### 11.2 いまの出力との差 (30 曲。同じ指標で近いジャンルも。`acid_techno_source` の `--nocapture`)

「上モノの主役」は acid-techno の後は `acid_main` (ドロップの 303 のパターン)、ほかは主旋律 `lead`。

| 指標 | 本場 | acid-techno 前 | acid-techno 後 | acid-house | hard-techno | peak-time |
|---|---|---:|---:|---:|---:|---:|
| **ドロップの上モノの主役の繰り返しの長さ (小節)** | 1 小節 (か 12 段) の単純な型 | **15.6** | **3.8** | 15.4 | 16.0 | 15.4 |
| ドロップの上モノの主役の音程の種類 (ピッチクラス) | (未確認。単純な型) | 6.3 | 3.0 | 6.2 | 6.3 | 5.7 |
| ドロップの上モノの主役の音数 / 小節 | (未確認。16 分の段) | 5.3 | 10.2 | 3.2 | 2.1 | 3.6 |
| **ドロップの上モノの主役の 8 分より長い音** | 無い (16 分の段。長い音はスライドで繋ぐ) | **0.17** | **0.00** | 0.46 | 0.22 | 0.24 |
| **ドロップの上モノの主役のスライド (違う高さへのタイ)** | 選んで置く | **0.04** | **0.23** | 0.05 | 0.02 | 0.01 |
| 主題 (lead) の無いドロップ | (未確認) | 0 / 73 | 38 / 73 | 0 / 85 | 51 / 97 | 0 / 80 |
| ドロップの 303 の本数 / 小節 | 重ねる | 2.0 | 2.5 | 1.0 | 0.0 | 0.63 |
| ドロップの主旋律のハモリ (2 音目) の小節 | 303 はモノ | 0.28 | 0.25 | 0.22 | 0.17 | 0.24 |
| ドロップで 303 でない上モノ (pad・chords・lead2・keys・vox) の鳴る小節 | 食い違い | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| ドロップでベース (`bass`) の鳴る小節 | 未確認 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| BPM | 125〜140 (一覧記事) | 130〜138 | 同じ | 118〜125 | 145〜155 | 124〜132 |
| 旋法 | 未確認 | 短調 14・フリギア 9・ドリア 7 | 同じ | 短調 17・長調 9・ドリア 4 | 短調 16・フリギア 11・ドリア 3 | 短調 17・ドリア 9 ほか |

外れの大きい順: ① **ドロップの上モノの主役が 16 小節の主題** (繰り返しが見つからない。peak-time・acid-house と同じ形)。本場は 1 小節の
303 の型の反復で、展開はフィルタ。② **主役の 303 にスライドが無い** (主題のトラックはハモリのために 2 声で、グライドが効かない)。
③ 主役の 303 が伸ばす音 (主題の型の末尾の長い音) を弾く。303 の段は 16 分で、長い音はスライド (タイ) でしか出ない。
BPM・歪み・303 を重ねること・フィルタで展開することは本場どおり。

### 11.3 直した点

- **ドロップの主役を 303 のパターンの繰り返しに** (`drop_line`、`Hooks::mixed`、新しいトラック `acid_main`): ドロップ (フェイクを除く) の全小節に、
  曲ごとの 4 小節のパターン (`main_line`) を繰り返す。
  - 16 段の型 (7 割): 1 小節の型を 3 回 + 4 小節目の後ろ 4 段だけ別の型 ([A3] の「単純な反復に 1〜2 か所の飾り」)。
  - 12 段の型 (3 割): 12 段を繰り返し、4 つ打ちに対してずれていく ([A3] [A7])。4 小節ごとに頭へ戻る。
  - 音は曲の主音から読む度数 (主音 4・オクターブ上 2.5・5 度・下の ♭7・3 度、密度 0.55、アクセント 0.3、スライド 0.5。`acid::Line` の値 `MAIN`)。
    和音が動いても主音のまま (`Follow::None`。hard-techno のループと同じ)。主の型はアクセントが音の 2〜4.5 割・スライドが 1 つ以上のものを
    引き直して選ぶ (多すぎると平らになる [A7])。小節の終わりと型の終わりではスライドしない。
  - 音色は主題の 303 と同じ波形・レゾナンス・歪み (`drive`) で、**モノ + グライド 60 ms** (スライドが効く)、主題の 1 オクターブ下。
    16 分のステップ型 LFO (専用の乱数 `step:main`)。音量 0.23、左右に跳ねるディレイ (mix 0.2) で少し広げる (共通の検査
    `stereo_width_and_mono` の S/M −10.5 dB 以上。ディレイ 0.12・音量 0.26 では acid-techno が −10.6 dB で当たった)。カットオフはドロップの長さ全体でゆっくり開く (350 → 2400 Hz、最後のドロップは 450 → 3000 Hz)。
  - 乱数は新しい系列 `acid-main`・`step:main`。
- **主題は最後のドロップまで取っておく**: 最後でなく、すぐ後にドロップが続かないドロップ (30 曲で 38 / 73) から主題・ハモリ・オクターブ上の重ね
  (`lead`・`lead2`) を外した (hard-techno の `drop_riff` と同じ選び方)。最後のドロップは 303 のパターン + 2 本目の 303 + 主題の 303 (3 本)。
  主題はビルド・ブレイク・イントロの予告に残る。
- 聴こえ方: 最初のドロップ (と途中のドロップ) は、低めの 303 が 1 小節の型をアクセントとスライドで「曲げ」ながら繰り返し、その上で 2 本目の 303
  が絡み、フィルタが 16 小節かけてゆっくり開いていく。旋律らしい主題は最後のドロップで初めて全部が乗る。
- 検査 `acid_techno_source` (30 曲): 繰り返しの長さ 4.5 小節以下でほかの 3 つの 1/3 以下、伸ばす音 5 % 以下 (ほかは 15 % 以上)、スライド 1 割以上
  (ほかは 6 % 以下)、主題の無いドロップ 4 割以上 (acid-house・peak-time は 0)、ドロップの 303 が 2 本以上 (ほかは 1 本以下)。
  `acid_techno_shape` のアクセントの割合は主題の 303 とドロップの主役の 303 の両方で数える。
- アプリの説明文 (`genre_blurb`): 「303 を重ね、ドロップは 1 小節の型をスライドさせて繰り返す」「旋律は最後のドロップまで取っておく」に。

### 11.4 直さなかった点と理由

- **主題の 303 のハモリ (2 声)**: 303 はモノだが、共通の検査 `lead_harmony` (全ジャンルでハモリのある曲 78 % 以上) のために主題のトラックは 2 声
  (7 章)。ハモリは最後のドロップの主題にだけ残る。検査は変えない。
- **主題そのもの**: ユーザーの決定「acid techno は 303 がリード、主旋律の無いのが普通のジャンルはリフとして置く」を残した。主題 (リフ) は 303 で弾き、
  ドロップの主役も 303 にしたので、決定とぶつかってはいない。主題の型 (`ACID`) は変えていない (ブレイク・ビルドでも使うため)。
- 303 でない上モノ (ドローンのパッド・スタブ・鍵盤・ロングトーン): 出典が食い違う (「削ぎ落とした」[A10] と「uplifting / melodic synths」[A9])。質問 2。
- ベースのサブ: 303 がベースを兼ねるかの出典が無い。質問 1。
- BPM 130〜138: 出典 (一覧記事) の 125〜140 に入る。パックは 150 もある (hard acid)。変えない。
- ブレイクでスライド・アクセントを外す [A7]: 1 件だけ。
- 構成の長さ・ハット・旋法: 未確認。

### 11.5 仮に決めた点 (と当たった共通の検査)

- 共通の検査 `stereo_width_and_mono` (S/M −10.5 dB 以上) に当たった (中央の 303 が増えて −10.6 dB)。検査は変えず、`acid_main` のディレイを
  左右に跳ねる量を増やし音量を下げて通した (11.3)。

- 12 段の型の割合 0.3、16 段の型の飾りを 4 小節目の後ろ 4 段にすること、度数の重み・密度 0.55 — **憶測** (出典は「定番の技」「1〜2 か所の飾り」だけ)。
- ドロップの主役を主題の 1 オクターブ下に置くこと、和音を追わず主音のままにすること — 憶測 (hard-techno の [H2] に揃えた)。
- 主題を外すドロップの選び方は hard-techno と同じ (出典なし)。

### 11.6 ユーザーへの質問の案

1. アシッドテクノのドロップで、303 の下に別の低いベース (サブ) は鳴っていますか? それとも 303 とキックだけで低音を出していますか?
2. ドロップで 303 以外の音 (パッド・和音・シンセのメロディ) はよく鳴っていますか? (よくある / ときどき / ほとんど無い)
3. 303 の型は、コードが変わると一緒に移りますか? それとも曲の主音のままですか?
4. 303 の型は 1 小節がそのまま繰り返されますか? それとも小節ごとに少しずつ違いますか? (12 段のように拍とずれていく型はよく聴きますか?)
5. 303 は同時に何本くらい聴こえますか? (1 本 / 2 本 / 3 本以上)
6. テンポは 130〜138 で合っていますか? もっと速い (140〜150) 曲が多いですか?

### 11.7 出典

- [A1] Wikipedia: Acid techno https://en.wikipedia.org/wiki/Acid_techno
- [A2] Wikipedia: Acid house https://en.wikipedia.org/wiki/Acid_house
- [A3] MusicRadar: The producer's guide to the Roland TB-303 https://www.musicradar.com/news/producers-guide-roland-tb-303
- [A4] MusicRadar: How to make a 303-style acid bassline in Ableton Live https://www.musicradar.com/tuition/tech/how-to-make-a-303-style-acid-bassline-in-ableton-live-218788
- [A5] Roland: Beyond acid https://articles.roland.com/beyond-acid-pushing-the-tb-303-into-new-sonic-territory/
- [A6] Syntorial: Roland TB-303 bassline https://www.syntorial.com/tutorials/roland-tb-303-bassline/
- [A7] Roland: TB-303 の打ち込み (classic acid) https://articles.roland.com/?p=92325
- [A8] Attack Magazine: Tearing acid techno bassline with SynthMaster 2 https://www.attackmagazine.com/technique/tutorials/tearing-acid-techno-bassline-with-synthmaster2/
- [A9] Red Bull Music Academy: London acid techno https://daily.redbullmusicacademy.com/2016/06/london-acid-techno-feature
- [A10] The Ransom Note: Gone To A Rave #13: Acid Techno https://theransomnote.com/?p=9851
- [A11] Melodic Distraction: Backtracks — Hardfloor Acperience 1 https://www.melodicdistraction.com/backtracks-hardfloor-acperience-1 (検索の抜粋。「up to six 303s」は伝聞)
- [A12] Mixmag: Josh Wink, Higher State of Consciousness https://mixmag.net/feature/josh-wink-tells-us-how-he-really-made-higher-state-of-consciousness
- [A13] ZIPDJ: Techno BPM (一覧記事。信頼度低) https://zipdj.com/?p=35416
- [A14] EDMsauce (一覧記事。信頼度低) https://www.edmsauce.com/?p=46192
- [A15] Loopmasters: Acid Techno (129 BPM) https://www.loopmasters.com/genres/169-Acid-House/products/12256-Acid-Techno/
- [A16] Loopmasters: Sektor Hard Acid Techno (150 BPM) https://www.loopmasters.com/genres/40-Techno/products/20561-Sektor-Hard-Acid-Techno
- [A17] Loopmasters: Acid Techno Resonance (138 BPM。検索の抜粋) https://www.loopmasters.com/genres/199-Peak-Time-Driving/products/21343-Acid-Techno-Resonance
- [A18] Loopmasters: Chemical Rush Acid Techno (130 BPM。検索の抜粋) https://www.loopmasters.com/genres/169-Acid-House/products/18858-Chemical-Rush-Acid-Techno

## 12. ユーザーの仕様 (2026-12-16)

11.6 の質問への回答 (全文。ウェブの調査より優先する仕様。13 章でこれに合わせた)。

統括が acid-techno の照合のあとに出した 6 つの質問に対して、ユーザーが別の AI にまとめさせ、内容を見たうえで渡した文章。ウェブの調査より優先する仕様として扱う。

(回答の原文は公開のリポジトリには載せていない。)

### 12.1 ドロップの低域構成 (別サブベースの有無 vs 303 + キック)

(回答の原文は公開のリポジトリには載せていない。)

### 12.2 ドロップでの「303 以外の音 (パッド・和音・メロディ)」の有無

(回答の原文は公開のリポジトリには載せていない。)

### 12.3 303 パターンのコード追従 (コード移動 vs 主音固定)

(回答の原文は公開のリポジトリには載せていない。)

### 12.4 303 パターンの小節ループと拍ズレ

(回答の原文は公開のリポジトリには載せていない。)

### 12.5 同時発音する 303 の本数

(回答の原文は公開のリポジトリには載せていない。)

### 12.6 テンポ (BPM)

(回答の原文は公開のリポジトリには載せていない。)

### 12.7 要約

(回答の原文は公開のリポジトリには載せていない。)
