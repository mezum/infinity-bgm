# Chiptune (`chiptune`) の作曲ルール

- 実装: `crates/compose/src/compose/genre/chiptune.rs` (`seed_salt`: 5)。音色・トラックは `sound.rs` の `chip`
- テストと基準: `crates/compose/src/compose/tests/genre/chiptune.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/chiptune.txt`
- 作ったときの調査と仕様: [docs/genres.md](../genres.md) の「5. Chiptune」(この文書は照合の章だけ)

## 10. 本場との照合 (2026-12-16)

古い 14 ジャンルの照合 (docs/genres/tech-house.md 10 章と同じ手順)。制作の解説・音源の資料を調べ (10.1)、いまの出力を数え (10.2)、
出典の一致する差を直した (10.3)。チップチューンには EDM の「ドロップ」の文化が薄いので、ほかのジャンルの照合の型 (ドロップの頭を短い
ループに) は当てはめていない。ユーザーの決定「音量を 16 段にするだけ」(波形の量子化 `osc_bits`・`env_bits`) は変えていない。

### 10.0 想定のチップ

**NES / ファミコンの 2A03** (パルス 2 本 + 三角波 1 本 + ノイズ 1 本 + DPCM)。音色はパルス (デューティ 12.5 / 25 / 50 %)・三角波 (`tri4`、
音量の制御なし)・ノイズ、キックは DPCM 風 (7 bit・サンプルホールド)。Game Boy (パルス 2 + 任意波形 + ノイズ) や C64 SID (3 声・フィルタ)
は想定していない。

### 10.1 調査の要点

音源の資料 (NESdev Wiki・Pan Docs)・解説・楽曲分析の論文 (Music Theory Online の Faxanadu の分析) ほか 19 件。[CT9] は根拠の無い掲示板、
[CT12] は宣伝寄り。AI 生成のページ [CT20] の数値 (テンポ 160〜180) は採らなかった。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| 2A03 のチャンネル | パルス 2 (デューティ 12.5 / 25 / 50 / 75 %)・三角波 (音量の制御なし)・ノイズ・DPCM。どれも単音で、旋律に使えるのは 3 声 | [CT1] [CT2] [CT3] [CT7] [CT8] |
| 音量 | パルスとノイズは 4 bit (16 段)、三角波は鳴らすか止めるか | [CT3] [CT7] |
| 残響 | 回路が無い。エコーは譜面で重ねて作る | [CT10] [CT11] [CT16] |
| 役割 | パルス 2 本が旋律とハモリ、三角波がベース、ノイズが打楽器 | [CT10] [CT12] [CT13] |
| エコー | 同じ旋律をもう 1 本のパルスで遅らせて小さく (8 分遅れの例) | [CT10] [CT11] [CT15] |
| 和音 | 1 チャンネルで構成音を速く巡回させる (チップチューン全体の代表的な手法) | [CT5] [CT11] [CT12] |
| 和音 (日本の NES 曲) | パルス 2 本を 3 度・6 度などで平行させ、三角波のベースと合わせて和音を暗示する (伸ばした和音の塊ではない) | [CT10] [CT13] |
| ドラム | キック・スネアは三角波のピッチの急降下とノイズの組み合わせ、短いノイズがハット、スネアは DPCM も | [CT7] [CT10] [CT12] [CT15] [CT16] |
| ベース | 三角波 | [CT7] [CT10] |
| 装飾 | 長い音のビブラート、デューティの切り替え、トリル・ポルタメント | [CT5] [CT9] [CT10] [CT12] |
| テンポの細かさ | 1 フレーム (NTSC 60 Hz) 単位に量子化 | [CT1] [CT15] [CT16] |
| 構成 | 場面の間ずっとループ。形は曲ごとにまちまち (AAB・I A A'・SMB は Intro A B B C A D D C D) | [CT10] [CT11] [CT18] |

**1 つの出典だけの点**: 日本の NES 曲では高速アルペジオが少なく、欧州の作曲家 (Follin 兄弟など) が多用した [CT9] (掲示板・信頼度低)。
三角波が旋律を受け持つ曲・ノイズを使わない曲もある [CT10]。SMB の地上曲は 100 BPM のスウィング [CT13]。

**未確認**: ジャンル全体のテンポの帯、2 周目の転調の頻度、長調と短調の比率 (統計が無い。NES-MDB を数えれば分かる [CT19])、
Famichord の定義 ([CT7] [CT14] は言及だけ)、ゲームの BGM のバックビート / 4 つ打ちの割合、16 分の速い走句。

### 10.2 いまの出力 (30 曲。`chiptune_source` の `--nocapture`。16 分の格子で、曲全体)

パルスの声は、音色がパルスのトラック (`lead`・`lead_alt`・`pulse2`・`arp`) で同時に鳴っている音の数 (主旋律に重ねたハモリ `harm*`・
ビルドのロールを含む)。

| 指標 | 本場 (10.1) | 前 | **後** |
|---|---|---:|---:|
| パルスの声が 2 を超える格子 | 0 (パルスは 2 本) | **0.45** | **0.0015** (曲の最後の和音のヒットだけ) |
| パルスの声の最大 | 2 | 4 | 3 (同上) |
| パルスの声の平均 | — | 1.95 | 1.37 |
| 1 本のパルスのトラックで 2 音以上 | 0 | 0.065 (主旋律のハモリ) | 0.0015 (同上) |
| 三角波が 2 音以上 | 0 | 0 | 0 |
| 音程のある声 (パルス + 三角波) が 3 を超える格子 | 0 | 0.45 | 0.0015 |
| アルペジオ (`arp`) の鳴る小節 | (日本型は少ない・欧州型は多い) | 0.61 | **0.10** |
| ノイズの打楽器 (キック以外) が同じ 16 分に 2 つ以上 | ノイズは 1 本 (+ DPCM) | 0.25 | 0.25 |
| パルスのトラックの数 (曲に出る名前) | 2 本を役割で使い分け | 3.6 | 3.6 |
| テンポ (平均) | 未確認 (SMB は 100) | 148.8 (140〜160) | 同じ |
| 旋法 | 未確認 | 長調 16・短調 10・ミクソリディア 4 | 同じ |

外れの大きい順: ① **ドロップ (主題 A・B の 2 周目以降) で、主旋律 + `pulse2` (エコー / 3 度下のハモリ) + `arp` (16 分のアルペジオ) + 主旋律に
重ねたハモリが同時に鳴り、パルスが 3〜4 声** (格子の 45 %)。2A03 ではパルスは 2 本で、作ったときの仕様 (docs/genres.md 5.6「Pulse2 = ハーモニー /
エコー / アルペジオ和音のいずれかを区間ごとに切り替え ... 同時に 2 つの役割を Pulse2 に与えない」) も守れていなかった。② ノイズの打楽器の重なり
(ハットとスネアが同じ拍): DPCM でスネアを鳴らせば 2 つ鳴るので外れとは言い切れない (10.4)。

### 10.3 直した点

- **パルスを 2 声に** (`chiptune::two_pulses`、`Hooks::finish`): 1 本目は主旋律 (`lead`・`lead_alt`)。2 本目は小節ごとに
  `pulse2` (エコー / ハモリ) > `arp` (アルペジオ) > 主旋律に重ねたハモリ (`harm*`) の優先で 1 つだけ。`pulse2` の鳴る小節にかかる 4 小節の塊から
  アルペジオを外し (`four_bar_grid` のため 4 小節単位。配置の頭はセクションの頭)、`pulse2` かアルペジオの鳴る小節にかかる主旋律のハモリを外す。
  乱数は使わない。
  - 聴こえ方: 主題 A・B の 2 周目以降 (山) で、16 分のアルペジオが消え、主旋律と 2 本目の矩形波のエコー (少し遅れて小さく) か 3 度下のハモリ、
    三角波のベース、ノイズのドラムだけになる。和音は旋律・ハモリ・ベースで暗示される (日本の NES 曲の書き方 [CT10] [CT13])。アルペジオは
    `pulse2` の休むところ (ブリッジの一部など、小節の 1 割) に残る。主旋律に重ねた 2 声のハモリは、`pulse2` もアルペジオも鳴らない所だけ。
- 譜面のダイジェスト: chiptune の `arp`・`lead` だけが変わる。
- 検査 `chiptune_source` (30 曲): パルスの声が 2 を超える格子 0.5 % 未満、三角波は単音、音程のある声が 3 を超える格子 0.5 % 未満、
  アルペジオの小節 5 % 以上、テンポ 140〜160。
- アプリの説明文 (`src/ui.rs` の `genre_blurb`):「速いアルペジオで和音を表す」→「2 本の矩形波の旋律とハモリ、三角波のベースで和音を表す」。

### 10.4 直さなかった点と理由

- **ノイズの打楽器の重なり** (25 %): DPCM でスネアを鳴らす書き方 [CT7] [CT10] [CT12] ならハットと同時に鳴る。キックも DPCM 風なので厳密には
  DPCM も重なるが、ループの clip の一部の打を消す変更になるので見送った (質問にする)。
- **高速アルペジオ (フレームごとの巡回) の和音**: いまの `arp` は 16 分のアルペジオ (和音には聞こえない速さ)。フレーム単位の巡回は音源側の
  機能が要る。日本の NES 曲には少ないという話 [CT9] もあり、作っていない。
- **テンポ 140〜160・長調が主・2 周目の転調 (`Lift::Last`)**: どれも出典で確かめられなかった (未確認)。作ったときの仕様のまま。
- **左右の広がり**: 実機はモノラルだが、S/M の基準は chiptune だけ -24 dB の決定のまま (`pulse2` を右、`arp` を左に振る配置は変えていない)。

### 10.5 仮に決めた点

- 2 本目のパルスの優先 (`pulse2` > アルペジオ > 主旋律のハモリ): `pulse2` のエコーとハモリは複数の出典が一致し ([CT10] [CT11] [CT15])、
  アルペジオは「日本の NES 曲には少ない」という弱い出典しか無いので後にした。**優先の順は憶測**。
- 4 小節の塊で外すこと: 出典ではなく、共通の検査 `four_bar_grid` (4 小節の格子) に合わせるため。

### 10.6 共通の検査で当たったもの

- `four_bar_grid`: 最初はアルペジオを 1 小節ずつ外したので、アルペジオの連なりが 4 小節の格子からずれた (33 件)。4 小節の塊で外す形にして通した。

### 10.7 ユーザーへの質問の案 (回答済み: 11 章)

1. 山 (主題の 2 周目以降) で、16 分のアルペジオが消えて「主旋律 + エコーかハモリ + 三角波のベース」の 3 声になりました。アルペジオが減って寂しいですか (いまアルペジオの鳴る小節は 6 割 → 1 割)。
2. 2 本目の矩形波は「エコー / ハモリ」を優先しました。アルペジオを優先する (エコーとハモリを減らす) 方が好みですか。
3. ハットとスネアが同じ拍で重なっています (実機ではスネアを DPCM にすれば鳴らせます)。重なりを消して、ノイズ 1 本らしく交互にしますか。
4. テンポは 140〜160 です (出典では確かめられず、スーパーマリオの地上曲は 100)。もっと遅い曲も出しますか。
5. 想定は NES (ファミコン) です。Game Boy や C64 (SID のフィルタの効いた音) 風の曲も欲しいですか。

### 10.8 出典

- [CT1] NESdev Wiki「APU」 https://www.nesdev.org/wiki/APU
- [CT2] NESdev「APU Pulse」 https://www.nesdev.org/wiki/APU_Pulse (抜粋のみ)
- [CT3] NESdev「APU basics」 https://www.nesdev.org/wiki/APU_basics
- [CT4] Pan Docs「Audio」 https://gbdev.io/pandocs/Audio.html
- [CT5] Wikipedia「Chiptune」 https://en.wikipedia.org/wiki/Chiptune
- [CT6] Wikipedia「MOS Technology 6581」 https://en.wikipedia.org/wiki/MOS_Technology_6581
- [CT7] Linus Åkesson「Platform hopping」 https://www.linusakesson.net/music/platform-hopping/index.php
- [CT8] MusicRadar のチップチューンの解説 https://www.musicradar.com/tutorials/many-games-were-replete-with-quirky-arpeggios-an-abundance-of-pulse-wave-based-lead-melodies-and-generally-frantic-delivery-exploring-the-retro-video-game-inspired-chiptune-universe
- [CT9] TASVideos「Why does NES music not use arpeggios?」 https://tasvideos.org/Forum/Topics/12037 (掲示板、信頼度低)
- [CT10] K. Cook「8-Bit Affordances: Faxanadu」Music Theory Online 29.3 https://www.mtosmt.org/issues/mto.23.29.3/mto.23.29.3.cook.php
- [CT11] C. Hopkins「Compositional techniques of chiptune music」 https://www.slideshare.net/slideshow/compositional-techniques-of-chiptune-music/43688017
- [CT12] Mega Cat Studios の FamiTracker の入門 https://megacatstudios.com/blogs/press/creating-music-and-sound-for-nes-games (宣伝寄り)
- [CT13] Wikipedia「Super Mario Bros. theme」 https://en.wikipedia.org/wiki/Super_Mario_Bros._theme
- [CT14] Linus Åkesson「Elements」 https://www.linusakesson.net/music/elements/index.php
- [CT15] NESdev「Audio drivers」 https://www.nesdev.org/wiki/Audio_drivers
- [CT16] Pently の説明書 https://pineight.com/nes/pently_manual.html
- [CT17] Dn-FamiTracker のヘルプ https://dn-programming-core-management.github.io/Dn-help/hlp/control_panel.htm (抜粋のみ)
- [CT18] LibreTexts「8-bit fun」 https://human.libretexts.org/Courses/Prince_Georges_Community_College/Music_Appreciation:_A_Topical_Approach_to_Music_Genre_and_Style/14:_Music_in_Video_Games/14.02:_8-bit_fun_Music_and_Sound_in_1980s_video_games
- [CT19] NES-VMDB の論文 https://arxiv.org/abs/2404.04420 (抜粋のみ)
- [CT20] Suno のページ (AI 生成。採らなかった)

## 11. ユーザーの回答 5 通目の仕様 (2026-12-16 夜)

10.7 の質問への回答。ウェブの調査 (10 章) より優先する。原文 (全文):

(回答の原文は公開のリポジトリには載せていない。)

### 11.1 仕様との照合

| 項目 | 仕様 | いま | 扱い |
|---|---|---|---|
| 1 矩形波の 2 本目 | 基本は主旋律に 3 度 / 6 度のハモリかエコー。高速アルペジオは主旋律の休みや、和音を聞かせたい所に使う | 2 本目は `pulse2` (エコー / ハモリ) を優先、空いた所 (小節の 1 割) でアルペジオ (10.3) | 数えた結果ほぼ合っている。変えない (下) |
| 2 ノイズのドラムの重なり | 同じ拍のスネアとハットは重ねてよい (スネアを優先) | 重なる (ノイズの発音の 25 %) | 変えない |
| 3 テンポ | 140〜160 | 140〜160 (平均 148.8) | 変えない |
| 4 Game Boy・C64 | ファミコン (2A03) の音源だけでよい | 2A03 だけ | 変えない |

- 質問 2 (アルペジオを優先するか) は「エコー / ハモリが基本」で、いまの優先の順 (`pulse2` > アルペジオ > 主旋律のハモリ。10.5 で憶測と
  書いたもの) が仕様で確定した。

**主旋律が休む隙間の数え方** (`chiptune_source` の `--nocapture`、30 曲): 主旋律 (`lead`・`lead_alt`) が 1 拍 (16 分 4 つ) 以上続けて
休み、前後 2 小節以内に主旋律がある所 (フレーズの切れ目) を 16 分の格子で数え、そこで 2 本目のパルスが何を鳴らすかを見た。

| 隙間の格子 (30 曲の合計) | アルペジオ | `pulse2` (エコー / ハモリ) | どちらも無し |
|---:|---:|---:|---:|
| 212 | 114 (54 %) | 21 (10 %) | 77 (36 %) |

- 主旋律は 2 小節の型を続けて弾くので、1 拍以上休む隙間そのものが少ない (1 曲に平均 7 格子、2 拍に満たない)。その半分以上でアルペジオが
  鳴っている (アルペジオは `pulse2` の休む所に残る作りで、`pulse2` はエコー / ハモリなので主旋律と同じ所で休むため)。
- 残りの「どちらも無し」は 30 曲で 77 格子 (1 曲に 1 拍弱)。ここにアルペジオを足すには 4 小節の塊 (`four_bar_grid`) で置くアルペジオを
  拍の単位で差し込む必要があり、聴こえる差が小さいので**入れていない** (見送り)。
- 和音を聞かせたい所という条件は箇所の決め方が仕様に無いので触っていない。
- 検査 `chiptune_source` に足した: 隙間の 4 割以上でアルペジオ、5 割以上で 2 本目 (アルペジオか `pulse2`) が鳴る (**基準の値は憶測**。いまの値
  54 %・64 % を落とさない下限)。
- 譜面は変えていない (ダイジェストは変わらない)。
