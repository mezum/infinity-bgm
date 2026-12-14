# 新しいジャンルの追加: 調査と計画

> ジャンルの名前の付け直し (2026-12-14): edm → `bigroom` (Big Room)、house → `pianohouse` (Piano House)、techno → `peaktime` (Peak Time Techno)、trance → `uplifting` (Uplifting Trance)、dubstep → `melodicdubstep` (Melodic Dubstep)、hardstyle → `euphoric` (Euphoric Hardstyle)。旧名の別名は無い。日付つきの調査・記録の本文は書いた時点の旧名のまま (テスト名・ファイル名・コマンド例は新しい名前に直した)。

要望 (ユーザー): 「ジャンルを増やしたい。今ある音源やパラメータで比較的音源を再現できるジャンルをまずは追加したい。足りない音源は合成で作成できそうであれば追加実装して欲しい。」

この文書は調査と計画だけで、製品コードは変えていない。ビルドとテストも動かしていないので、コードの記述はすべて読んで確かめた内容。
出典の扱いは [genres.md](genres.md) と同じにした。出典の本文で確かめたものには URL を付け、出典が見つからないものには「推定」と書く。
出典の調査は 2026-12 に 3 回に分けて行い、計 40 件ほどの記事・Wikipedia の本文を読んだ。

---

## 0. 実装の状況 (2026-12)

- **techno は実装済み**。仕様は [genres.md](genres.md) 5b 章、音は [sound_design.md](sound_design.md) の「テクノ」。
- 先に 6 章の整理のうち 2 つを済ませた (既存 5 ジャンルの譜面は不変):
  - ジャンルの一覧を `Genre::ALL` / `name` / `label` の 1 か所にした。CLI のヘルプ・エラーメッセージ・GUI のトグル・テストの配列はそこから作る。
  - `family()` (Dance / Euro / Chip) を作り、チップ・ユーロビート・ダンス系の判定をそれで書いた。
- リバーブの `dry` (5 章の 5) も足した (ランブルに使う。既定 1.0 で既存の譜面の音は不変)。
- 4.3 の計画から変えた点:
  - スケールは minor 0.5 / dorian 0.3 / phrygian 0.1 / mixolydian 0.1。転調はしない (計画は 10%)。
  - 彩りは n_hook 0。短調の V と減和音も使わない (スタブ・アルペジオをスケール内の音だけにするため)。
  - メロディは音数 3〜5・p_repeat 0.1・pickup 0.6。計画の値 (p_repeat 0.35・Pedal 0.45) では同音が 0.37〜0.39 になり、`melody_quality` の外れ値になった。
  - 検査はコードで書ける形にした (`peaktime_shape`・`peaktime_sound`)。計画の「キック ≥ 95%」「明るさスコアが house より低い」は、横断のテスト (`intro_outro_kinds`・`mood_report`) で見ている。
  - `examples/gen_peaktime.yaml` は実装の時点では作らず、2026-12-11 に examples を作り直したときに足した ([examples.md](examples.md))。

- **deep house も実装済み** (house と別のジャンル、`--genre deephouse`)。仕様は [genres.md](genres.md) 5c 章、音は [sound_design.md](sound_design.md) の「ディープハウス」。既存 6 ジャンルの譜面と examples / fixtures の PCM は不変。
  - テンポは 118〜125 (計画の 120〜128 より house の下に寄せた)。スケールは minor 0.4 / dorian 0.4 / major 0.2、転調しない。
  - スウィングは `sound::groove` をジャンルの表 (`swing`: 量の候補と掛けるトラック) にして足した。house の値と乱数の使い方はそのまま。ディープハウスは 38 / 39 (59.4 / 60.9 %) をハット・シェイカー・パーカッション・ベース・スタブに。
  - プリセットは計画どおり 5 種。名前は `tech_roll_bass` → `deep_roll_bass` (ジャンルの接頭辞を揃えた)。キット `deep` を足した。
  - スタブは `[1 3 5 7 9]`。9 度が短 9 度になる和音の小節は 7 度までの版にする後処理 (`deephouse::safe_ninths`) を足した (計画に無かった。長調の iii・短調の v で濁るため)。
  - ベースの型は `bass_deep` (キックの間) と `bass_tech` (計画の 1・5・9・12・15)。`bass_tech` の曲 (約 3 割) はローリングベースにして、曲全体の音量をマスターで 1.08 倍に揃える (`deephouse::master_trim`)。
  - コードメモリー (形のまま半音で平行移動) と声ネタは見送った (記法の追加が要る / 合成では難しい)。
  - 横断のテストで直したのは 3 つ (docs/metrics.md 7 章)。検査は `deephouse_sound`・`deephouse_shape`・`deephouse_loudness`。

- **dubstep も実装済み** (メロディック / チルステップ寄り、`--genre melodicdubstep`)。仕様は [genres.md](genres.md) 5d 章、音は [sound_design.md](sound_design.md) の「ダブステップ」。既存 7 ジャンルの譜面と examples / fixtures の PCM は不変。
  - 見積もり: 「入れやすい」と判断した。5 章の 2 (ビートの系統) を作らずに済んだ。編曲は 4 つ打ちの `dance_section` で組み、編曲の最後に `melodicdubstep::half_time` がビルド・セットアップ・イントロ・アウトロ以外のキック・バックビート・裏のオープンハットをハーフタイムの clip に差し替える (1 小節の clip の名前を替えるだけ)。4 つ打ちを前提にした処理 (four_stop・展開直前のリズム変化・ギャップ) はそのまま働く。
  - LFO のテンポ同期とレートの切り替えはエンジンに既にあった (フィルタの LFO は周期が拍で、位相は曲頭からの拍。`filter.lfo_period` をオートメーションで書き換えられる)。エンジンは変えていない。
  - 計画から変えた点: テンポは 136〜144 (計画 138〜142)。スケールは minor 0.6 / major 0.3 / dorian 0.1 (配信向けに長調も)。転調しない。ドロップのキックは 1 拍目 + 3 拍目か 4 拍目の裏。スウィングは掛けない。
  - 重ねる繋ぎ (trance・chiptune と重なる): 重ねる区間はセットアップ・イントロ・アウトロだけなので、そこを 4 つ打ちのまま残し、繋ぎの種類は絞らなかった (`Genre::family()` は Dance)。
  - プリセット 7 種 (`dub_wobble`・`dub_reese`・`dub_sub`・`dub_pad`・`dub_lead`・`dub_keys`・`dub_siren`) とキット `dub`。検査は `melodicdubstep_sound`・`melodicdubstep_shape`・`melodicdubstep_loudness`。
  - 見送り: フォルマント (ヨイ)・24 dB/oct・LFO のサンプル&ホールド (5 章の 7・10・12)、ブロステップのグロウル (配信の方針)。`examples/gen_melodicdubstep.yaml` は 2026-12-11 に examples を作り直したときに足した。

- **synthwave も実装済み** (`--genre synthwave`、別名 `outrun`・`retrowave`)。仕様は [genres.md](genres.md) 5e 章、音は [sound_design.md](sound_design.md) の「シンセウェーブ」。既存 8 ジャンルの譜面と examples / fixtures の PCM は不変。
  - テンポは 104〜116 (計画 100〜118)。DJ の繋がりのため遅い帯の上側にした: 上端 115〜116 は deep house (118〜) と重ねる繋ぎができる。それより下は重ねない繋ぎ。
  - 構成はユーロビートの文法ではなく `form::dance` (計画の案から変えた。genres.md 5e.2)。系統は Dance。
  - ゲートリバーブは計画の `gate` エフェクト (R2) を作らず、キット `retro` のスネアの声の中で尾を急に切る形にした (`synth.rs` の `GATE_SEC`)。
  - ヴァースのキック (1・3 拍 + 最後の 16 分)・ハットのフリック・タムのフィルは、編曲の最後に `synthwave::verse_beat` が clip を差し替える (dubstep の `half_time` と同じ形)。
  - プリセット 6 種 (`synth_bass`・`synth_pad`・`synth_brass`・`synth_arp`・`synth_lead`・`synth_keys`) とキット `retro`。検査は `synthwave_sound`・`synthwave_shape`・`synthwave_loudness`。
  - 計画の検査のうち「A メロにキックの無い拍がある」はヴァースのキックの位置 (0・8・15 の 16 分) で見る。ベースの 16 分の強さの均一はパターンに強さを書かないこと (`@` が無い) で見る。
  - 見送り: 和音のピッチベンド・FM のフィードバック (5 章の 8・9)、テープの揺れ、速いアウトラン (128〜140)。

- **nu-disco も実装済み** (`--genre nudisco`、別名 `nu-disco`・`disco`)。この文書の候補には無かったジャンルで、調査は [genres.md](genres.md) 5f 章の D1〜D6 (本文を読んだのは D1〜D4)。音は [sound_design.md](sound_design.md) の「ニューディスコ」。既存 9 ジャンルの譜面と examples / fixtures の PCM は不変。
  - テンポは 112〜122。出典は 110〜130 だが、DJ で synthwave (〜116) と deep house (118〜) の間を埋め、synthwave・deep house・house・techno の端と拍を重ねる繋ぎができる帯にした。
  - 構成は `form::dance`、系統は Dance。ブレイクか落ちサビを必ず入れる (house はブレイク必須。ブレイクだけにすると落ちサビが 40 曲に 0 曲になり、`wind_chime_is_smooth` の上昇のチャイムが出なかった)。ヴァースとドロップの上物だけ `nudisco::verse`・`nudisco::drop` で置く。
  - フレンチ・タッチのフィルタのループ: 鍵盤の刻みとギターのチェーンの頭に固定のローパスを置き、ヴァースでカットオフを開く (エンジンの追加なし。`fx.filter.cutoff` のオートメーション)。
  - 9 度の和音は `deephouse::safe_ninths` を接頭辞の引数で共用した。`chord_near` の 9 度は内声の `2` で書く (度数 9 だとトップノートが跳ぶ)。
  - プリセット 6 種 (`disco_bass`・`disco_strings`・`disco_clav`・`disco_keys`・`disco_gtr`・`disco_vox`) とキット `disco`。検査は `nudisco_sound`・`nudisco_shape`・`nudisco_loudness`。
  - 横断のテストで直したのは: 長調系を半分以上 (`mood_limits`。major 0.45 → 0.55)、ベースの 4 度超の跳躍 (5 度圏の進行を減らした)、同音の連続 (ビルドの「IV に留まる」を外した)、弱起 (モチーフの頭を 1 拍目に)、ハモリのある曲の割合 (リードを 3 声に)、4 小節の格子 (駆け上がりの clip を `fill_` で始めて飾り扱い)、単体の音量 (`new_sounds_sane`: ギターをバンドパスからレゾナンスのローパスのオートワウに、クラビのサステインを下げた)、ロングトーンの音量 (`melody_parts_per_genre`: vox 0.15 → 0.22)、上昇のチャイム (`wind_chime_is_smooth`: 落ちサビを残す・チャイムの確率をハウスと同じに)。
  - 見送り: トークボックス・声ネタ、ストリングスのヒット、`lead_alt` (サビ以外で lead が鳴らない)。

- **psytrance も実装済み** (プログレッシブ寄り、既定で有効。`--genre psytrance`、別名 `psy`・`psy-trance`)。仕様は [genres.md](genres.md) 5g 章 (出典 P1〜P6)、音は [sound_design.md](sound_design.md) の「サイケデリックトランス」。既存 10 ジャンルの譜面と examples / fixtures の PCM は不変。
  - テンポは 136〜145 (計画 136〜146)。トランス・ダブステップ・チップチューンと拍を重ねる繋ぎができる。
  - スケールは minor 0.5 / phrygian 0.35 / major 0.15 (計画 phrygian 0.45 / minor 0.45 / major 0.1)。明るさの設定は major まで (7 の質問 8)。転調しない。フリギア・ドミナントは見送り。
  - 構成は `form::dance`、系統は Dance。谷はトランスと同じく 32 小節のブレイクも許す。ヴァースとドロップの上物だけ `psytrance::verse`・`psytrance::drop` で置く。
  - 計画から変えた点: メロディは音数 4〜9・p_repeat 0.15・線 0.5 (計画の p_repeat 0.5・Pedal 0.4 / Repeat 0.4 はテクノと同じく `melody_quality` を外れる)。「16 分の 3 連打の割合 ≥ 0.7」は「ドロップの頭のベースが 16 分で転がる型 (KBBB・KBB) が半分以上」(実測 9 割) に、「フリジアンの曲 ≥ 3 割」は 2 割以上 (実測 20 曲で 4 曲。明るさの「おまかせ」がスケールを寄せる) にした。
  - プリセット 5 種 (`psy_bass`・`psy_acid`・`psy_fm`・`psy_lead`・`psy_zap`) とキット `psy`。パッド・鍵盤・ロングトーン・シーケンスの一部はテクノ・ダブステップの既存の音源を候補にした (`techno_drone`・`dark_pad`・`dub_air_pad`・`techno_fm_pluck`・`techno_keys`・`dub_bell_keys`・`techno_vox`)。検査は `psytrance_sound`・`psytrance_shape`・`psytrance_loudness`・`psytrance_presets_level_matched`。
  - 横断のテストで直したのは: 頂点の前の sus4 (フリギアの v は減三和音なので bVII に戻すと sus4 だけ残って解決しなかった。`spice_rules`)、ビルドの型の偏り (`build_progressions`)、山のブロックの厚み (テクノと同じシェイカー。`climax_alignment`)、ズワップを副のシーケンスの後だけに (`climax_alignment`)、跳躍の後の反行 (`melody_quality`)、主旋律の層の音量 (`lead_layers_sane`。FM の芯に FM の重ねは位相が揃って音量だけ上がるので相性の表で外した)。

### techno で実際に触った箇所

| ファイル | 内容 |
|---|---|
| `crates/core/src/score.rs` | `Genre::PeakTime` を enum の**末尾**に足した (乱数の種 `genre as u64 + 1` が既存のジャンルで変わらないように)。表示順は `Genre::ALL` で House の次 |
| `crates/compose/src/compose.rs` | `family`・`bpm_range`・`scales`・`mood_scales`・`progs`・n_hook・転調の対象・Kit (ベース・スタブ・アルペジオ・パーカッション)・`compose_melody`・`master_volume`・PATTERNS (`tstab_*`・`arp_techno`・`perc_techno`・`ride_eighths`)・`layer_low` (ランブル)・`layer_copies` (繰り返しの途中からの lead2)・`dance_section` (ヴァース・ビルド・ドロップ・ブレイク)・短調の V を v に戻す処理 |
| `crates/compose/src/compose/form.rs` | head・arc・p_build16・p_quiet・valley・Epic の中盤・p_gap・GapFill |
| `crates/compose/src/compose/ending.rs` | setup のベース・イントロ / アウトロの型の重み |
| `crates/compose/src/compose/harmony.rs` | colorize の重み・`dim_budget`・ビルドの型の重み (`is_dim` を pub(super) に) |
| `crates/compose/src/compose/rhythm.rs` | `bass_techno`・main_choices / sparse / dense・p_fill・accents |
| `crates/compose/src/compose/sound.rs` | `choose` 系の腕 (使わない仮の値)・`choose_layers`・`kit_of`・`kick_inst` (主音に tune)・ハットの EQ・パーカッション・チャイム・`instruments`・`define_tracks` で `peaktime::tracks` を呼ぶ |
| `crates/compose/src/compose/genre/peaktime.rs` (新規) | 音程のあるパートのトラック (`tracks`) と `Style` TECHNO |
| `crates/core/src/synth.rs` | プリセット 8 種・キット `techno` |
| `crates/core/src/fx.rs` | Reverb の `dry` |
| `src/ui.rs`・`crates/player/src/dj.rs` (テスト) | ジャンルの数に依存した書き方を `GENRES` に |
| テスト | 横断のテストの分岐 (docs/metrics.md 7 章)、`peaktime_sound`・`peaktime_shape`・`peaktime_report`、`new_sounds_sane` にテクノのプリセット |

### 次のジャンルを足すときの手順 (techno での実際)

1. `crates/compose/src/compose/genre.rs` の `Genre` の enum の**末尾**に足し、登録簿の表 (`BUILTIN`) の表示したい位置に
   名前・表示名・別名を書く (CLI・GUI・再開ファイル・テストの `GENRES` はここから作られる。2026-12-13 の段 1 で
   `ibgm-core` の `score.rs` から移した。docs/plugins.md 4.1)。
2. `cargo build` が示す網羅的な `match` の腕を埋める (techno では約 25 箇所)。`family()` の系統を決めると、`== / !=` の分岐の大半はそれで決まる。
3. 音程のあるパートは `crates/compose/src/compose/sound/<genre>.rs` に `tracks` と `Style` を置き、`define_tracks` から呼ぶ。sound.rs の `choose` 系の腕は使わない仮の値で埋めればよい。
4. 新しいパターンは PATTERNS に、乱数は新しいラベルで (既存の系列をずらさない)。
5. 既存のジャンルの譜面が変わらないことを確かめる (各ジャンル 10 seed・明るさ・`--after` の生成を分岐元と `diff`、examples / fixtures の PCM のハッシュ)。
6. 横断のテストを通す。ジャンルの性質で分ける検査は理由をコメントと metrics.md に書く。

## 0. まとめ (調査時点)

- **最初に足すもの** (推奨の順): **techno** → **deep house** → **synthwave** → **nu-disco / french house** → **psytrance**。
  - どれも 4 つ打ちで、既存の `dance_section` (house / trance / EDM の編曲) にそのまま乗る。
  - 音源も既存のプリセットとパラメータの調整で大半が作れる。
  - テンポは既存のジャンル (120〜160 BPM) の近くにあり、拍を重ねる繋ぎの相手がいる。synthwave だけは一部しか重ならない。
- **次の段階** (4 つ打ちでない編曲の仕組みを 1 つ足してから): liquid drum and bass、lo-fi hip hop、city pop、UK garage、dubstep、future bass。
- **後回し / 見送り**:
  - ambient: ドロップもドラムも無く、決定済みの仕様の多くとぶつかる。
  - hardstyle / gabber / happy hardcore: 配信 BGM としては疲れやすく、話し声の邪魔になる。
  - J-core: 声ネタが本体なので合成では再現しにくい。FM 音源風のゲーム音楽 (Mega Drive 風) なら可。
- **合成エンジンに足すと複数のジャンルで効く機能** (優先度順):
  1. スウィングの一般化 (小)
  2. 4 つ打ちでないドラムの編曲の系統 (中、作曲側)
  3. `gate` エフェクト (小)
  4. `drive` の波形の種類 (小)
  5. リバーブの `dry` (小)
  6. レコードのノイズ (小)
  7. フォルマントフィルタ (中)
  8. 和音のピッチベンド (中)
  9. FM のフィードバック / 4 オペレータ (中)
- **ジャンルを 1 つ足すときに触る場所**:
  - 分岐は本体のコードで約 150 箇所ある。内訳は `match` 約 77、`== / != Genre::` 63、`matches!` 8。
  - 網羅的な `match` はコンパイラが漏れを教えてくれる。漏れても気づかないのは `==` 側で、新しいジャンルは「その他」の扱いに落ちる。
  - 先に「ジャンルの一覧を 1 か所にする」「ジャンルの系統 (`Family`) を引く関数を作る」の 2 つの小さな整理をすると、追加 1 件ごとの作業が減る (6 章)。

---

## 1. 部品の棚卸し (今あるもの / 無いもの)

### 1.1 合成エンジン (`crates/core/src/synth.rs`、`crates/core/src/fx.rs`)

| 分類 | 今あるもの | 無いもの |
|---|---|---|
| オシレータ | `sine` / `saw` / `square` / `pulse` (duty, `pw_steps`) / `triangle` / `tri4` / `noise` / `lfsr` / `fm` (2 オペレータ、比・変調指数) / `ks` (撥弦)。ユニゾン 1〜16 (`detune`, `detune_shape`, `spread`, `uni_mix`)、サブオシレータ (波形を選べる)、`osc2` (音程・波形)、ノイズ (`noise_decay` / `noise_floor`)、高速アルペジオ (`arp`) | FM のフィードバック・3 オペレータ以上 (YM2612 / DX7 のアルゴリズム)、ウェーブテーブル、サンプル再生 |
| フィルタ | ボイスごとの SVF (LP / HP / BP、12 dB/oct)、フィルタ用エンベロープ、フィルタ専用の LFO (サイン、周期は拍)。チェーンの `filter` / `eq` (hp / lp / ピーキング / シェルフ) | 24 dB/oct (ラダー)、ノッチ、コム、フォルマント (母音) |
| エンベロープ | 音量 ADSR、`env2` (変調用)、カーブは exp / lin | |
| LFO | `lfo1` / `lfo2`: サイン / 三角 / 鋸歯 / 矩形。テンポ同期 (`sync` は拍)、遅延 (`delay`)。オートメーションで `lfo1.sync` などを書き換えられる (`SynthParams::set_param`) | サンプル&ホールド、ノートごとのリトリガ (LFO は全ボイス共通で、曲頭に位相を揃える) |
| 変調の宛先 | pitch / pw / cutoff / amp / pan / fm / decay / detune。変調元は lfo1・lfo2・env2・velocity・keytrack・random | |
| ピッチ | モノ (`voices: 1`) のレガートとグライド (タイ `~`)。`env2 → pitch` でしゃくりやピッチダイブ (ノートの頭だけ)。ビブラート | ポリフォニックのグライド・和音のピッチベンド (コードが動くときに滑らせる)、曲中の任意のベンドカーブ |
| ドラム | kick / snare / clap / hat / open_hat / tom / crash / ride / rim / cowbell / riser / fall / impact / sub_drop / uplifter / downlifter / wind_chime。キットは basic / house / trance / bigroom / euro / chip。逆再生 (`reverse`)、ノイズは white / lfsr / metal | シェイカー専用の種類 (hat の調整で代用している)、808 のロングキック専用 (kick の decay と tune で代用はできる)、ブレイクビーツの素材 (サンプル) |
| エフェクト | filter, eq, drive (tanh), crush (ビット数・ダウンサンプル), chorus, flanger, phaser, tremolo, ringmod, delay (テンポ同期・ピンポン・帰還のフィルタ), reverb (Freeverb 系・プリディレイ・ハイカット / ローカット), autopan, notepan, width, haas, comp (サイドチェイン可), duck (ノート同期) | gate (ゲートリバーブ)、ハードクリップ・ウェーブフォルダ、トランジェントシェイパー、テープの揺れ・レコードのノイズ専用 (コーラスの mix 1 で揺れだけは作れる)、リバーブのドライを消す設定 (`mix` は送り量で、ドライは常に残る) |
| 譜面 | 3 連符 (`8t`)、付点、タイ、拍数指定 (`0.28125b` のような任意の長さ)、オートメーション、拍子の変更 (`meter`)、テンポの変更 (`tempo`) | |

### 1.2 作曲側 (`crates/compose/src/compose.rs`、`crates/compose/src/compose/*.rs`)

- **スウィング**: `sound::groove` が clip のハット・シェイカーの 16 分を書き換える (54.7〜57.8 %)。今は house だけ。仕組みはジャンルを問わず使える。
- **3 連符**: 記法にはあるが、メロディの生成は 16 分のグリッドだけ (`melody::Style::cells`)。ドラムのパターンなら 3 連を書ける。
- **ハーフタイム**: `Var::HalfTime` (ドロップ)、`Var::Fake`、`Bridge` (キック 1 拍目・バックビート 3 拍目)、アウトロの half time 型。
- **4 つ打ち以外のドラム**: 無い。`dance_section` / `ending::dance_setup` / `dance_intro` / `dance_outro` は `b.put("kick", "four", ...)` で決め打ちしている。
  - `rhythm::accents` (展開の直前のリズム変化) も 4 つ打ちが前提。
  - テスト `intro_outro_kinds` はイントロの全拍にキックがあることを求めている。
- **和音のボイシング**: `follow: chord` の度数で書く (`[1 3 5 7]`、`9` も書ける)。転回形とベースのオクターブは `inversion.rs` が決める。
  - 同じ形のまま半音で平行移動するボイシング (deep house / dub techno のコードメモリー) は書けない。
  - これは [sound_design.md](sound_design.md) の「見送った提案」に挙がっている。
- **ボーカル的な音**: `choir_pad` (パルス × 3 をバンドパスで絞った「アー」) と `vox` トラック (歌メロ風のロングトーン) だけ。

### 1.3 既存の部品の一覧

- **プリセット 58 種** ([README.md](../README.md) の表):
  - 汎用 22: supersaw, pad, pluck, stab, reese, acid, sub_bass, fm_epiano, fm_bell, fm_bass, organ, ks_pluck, chip_square, chip_lead, パッド 8 種
  - ジャンル特化 24: house_* 5、trance_* 4、bigroom_* 3、euro_* 7、chip_* 5
  - 楽器系 12: rhodes, wurli, grand_piano, soft_piano, string_stac / legato / pizz / trem, gtr_power / mute / lead / clean
- **トラックの役割**: kick, clap / snare, hat, ohat, shaker, perc, crash, fall, riser, bass, sub, chords, pad, pad2, arp, lead, lead2, keys, vox, kick_sc, それに楽器系の追加トラック (ep, str, gtr など)。
- **曲ごとの音色の選択肢** (`sound::choose`):
  - Lead 12 種、Bass 10 種 (SawPluck / Acid / Fm / Reese / SawDrive / Octave / HouseOrgan / HouseFm / TranceRolling / Growl)
  - Chords 8 種、Arp 5 種、揺れ物 3 種 (chorus / flanger / phaser)
- **ベースのパターン** (`rhythm::BASS`): オフビート、ローリング (`.111`)、16 分全部、8 分のルート連打、持続音、ハウスのシンコペ、ギャロップ、8 分と 16 分のオクターブ、エレクトロ、トレシーロ、付点 8 分、ファンク、アシッド、三角波のアルペジオ / ルート + 5 度 / ウォーキングなど。
- **ドラム・コードのパターン** (`compose.rs` の `PATTERNS`):
  - ドラム: four, backbeat, on3, offbeat, eighths, sixteenths, euro_hat, shaker
  - パーカッション: perc_house / perc_trance / perc_tribal
  - コード: pad, pad7, stab, stab_off, gate, pluck, brass
  - アルペジオ 5 種、キメ、フィル
- **セクションの型** (`Part`): Setup, Intro, Verse, Build, Drop, Break, Outro, Riff, AMelo, BMelo, ThemeA, ThemeB, Bridge, Quiet。
  - 構成の生成 (`form.rs`) はダンス系 (`dance`)・ユーロビート (`euro`)・チップ (`chip`) の 3 つの文法。
  - エネルギーカーブの型は Two / Three / Early / Rising / Epic。変奏は Gap / HalfTime / Fake / Strip。
- **メロディの語法** (`melody.rs` の `Style`): TRANCE, HOUSE, EDM, EURO_RIFF / SABI / A / B, CHIP。
  - リズムのセル・音数・音域・跳躍・音型の重みを並べたデータなので、新しいジャンルは `Style` を 1 つ足すだけで作れる。

---

## 2. ジャンルを 1 つ足すのに必要な作業量

### 2.1 分岐の場所 (本体のコード、テストを除く)

| ファイル | `Genre::` の出現 | `match` (genre) | 主な関数 |
|---|---|---|---|
| `crates/core/src/score.rs` | enum 定義 | | `Genre` (serde の名前・別名) |
| `crates/compose/src/compose.rs` | 108 | 20 | `GENRES`, `FromStr`, `bpm_range`, `scales`, `mood_scales`, `progs` (サビ・A/B・ビルド・ブリッジの進行), `plan` (彩りの数・転調の対象と幅・キメ・`Kit`), `Sec::name`, `compose_melody` (ジャンルごとの主題の組み立て), `layer_copies`, `arrange` (チップか、それ以外は `dance_section` か), `dance_section` (`g == House` などの細かい分岐), `kick_fade_weights`, `master_volume` |
| `crates/compose/src/compose/sound.rs` | 58 | 16 | `choose` / `choose_layers` (音色の候補), `kit_of`, `kick_inst`, `drums`, `fx_tracks`, `perc_inst`, `bass`, `pad`, `chords`, `arp`, `leads`, `master_fx`, `instruments` (楽器系), `stereo`, `groove` (スウィングは house だけ) |
| `crates/compose/src/compose/form.rs` | 46 | 14 | `generate` (文法の選択), `head` (イントロの長さ), `dance` (カーブの重み・長さの確率), 変奏の確率, `vary` |
| `crates/compose/src/compose/rhythm.rs` | 27 | 6 | `main_choices`, `sparse`, `dense` (ベースのパターン), フィルの確率, `accents` の種類 |
| `crates/compose/src/compose/harmony.rs` | 26 | 8 | 転調の手法, ビルドの進行の型, 彩り (借用和音) の候補, sus / dim の予算 |
| `crates/compose/src/compose/title.rs` | 20 | 2 | 曲名のテーマの重み, 勢い |
| `crates/compose/src/compose/ending.rs` | 13 | 3 | イントロ・アウトロの型の重み, setup のベースの既定 |
| `crates/compose/src/compose/transition.rs` | 5 | 6 | 変わり目の FX |
| `crates/compose/src/compose/inversion.rs` | 5 | 1 | 転回形の文法 |
| `src/ui.rs` | 10 | 1 | `GENRES` (表示名), `[bool; 5]` のトグル, `genre_badge` |
| `src/main.rs` | | | ヘルプの文字列 (`--genre pianohouse|uplifting|...`) |
| `crates/player/src/dj.rs` | 8 | 0 | テストだけ (`genre_stats` が `[f64; 5]`) |
| `crates/core/src/synth.rs` | | | ジャンルのキット (`DrumKit`、`clap_shape`、`Drum::note_on` のキットごとの数値) |

`== / != Genre::` は 63 箇所あり、多くは「チップか、それ以外か」と「ユーロビートか、それ以外か」。
新しい 4 つ打ちのジャンルは、そのままでも `dance_section` と house / trance / EDM の「それ以外」の扱いに乗る。
その分、意図しない既定 (クラップ、パッドの量など) を拾っても気づきにくい。

### 2.2 新しいジャンルで触る箇所

1. `score.rs` の `Genre` に variant を追加 (serde の名前)。`compose.rs` の `GENRES`・`FromStr`・エラーメッセージ、`main.rs` のヘルプ、`ui.rs` の `GENRES` と `[bool; N]`。
2. コンパイラが示す網羅的な `match` に腕を足す (約 77 箇所)。主なもの:
   - `bpm_range`、`scales`、`mood_scales`、`progs`
   - `form::head` / `dance`、`rhythm::main_choices` / `sparse` / `dense`
   - `sound::choose` / `choose_layers`、`kit_of`、`kick_inst`
   - `harmony` の各表、`title::theme_weight`
3. `== Genre::X` の分岐を全部見直し、新しいジャンルがどちらに入るべきか決める (63 箇所)。
4. `melody.rs` に `Style` を 1 つと、`compose_melody` の腕。
5. 音色: `synth.rs` に新しいプリセット (と必要ならキット)。`sound.rs` で選ぶ。
6. テスト:
   - ジャンルを横断するテストは `GENRES` を回すので、新しいジャンルも自動で検査される。
     対象は構成・メロディ・和声・チェーン・ステレオ・setup・明るさなど。
     閾値に収まるように作る必要がある。
   - ジャンル固有の回帰テストを 1 つ足す (`pianohouse_sound`・`eurobeat_shape` と同じ形で `<genre>_shape`)。
   - `new_sounds_sane` は新しいプリセットの音量が ±6 dB に収まるかを見る。
   - `timbre_report` は「ジャンル間で同じ音色を使い回さない」(共有 0) を見ている。新しいジャンルにも別の音源を当てる必要がある。これは作業量を増やす要因になる。
7. 文書と見本:
   - [genres.md](genres.md) に節を足し、`README.md` の「ジャンル別のパラメータ」の表に列を足す。
   - [metrics.md](metrics.md) の表に列を足す。
   - `examples/gen_<genre>.yaml` (`reports/examples.rs` で生成)。
   - [sound_design.md](sound_design.md) の「ジャンル別の音源の現状」。

**見積もり**: 4 つ打ちのジャンルなら、1 件は 1 人で 1 回 (中規模の PR) の大きさ。
6 章の整理を先にやれば、1〜3 の機械的な部分が半分ほどになる (推定)。
4 つ打ちでないジャンルは、先に 4.2 の「ビートの系統」を 1 回作ることが前提になる。

---

## 3. 候補の評価

再現度は 5 段階 (5 = 既存の部品でほぼ本物)。作業量は小 / 中 / 大。
DJ の欄は、拍を重ねる繋ぎ (±3 BPM、`next_genre`) の相手になる既存・新規のジャンル。
配信 BGM の欄は、長時間流して疲れないか・話し声の邪魔にならないか。

### 3.1 比較表

| 候補 | テンポ (生成案) | ドラム | 再現度 | 作業量 | DJ との相性 | 配信 BGM | 足りない部品 |
|---|---|---|---|---|---|---|---|
| **techno** (peak-time / melodic) | 124〜132 (128) | 4 つ打ち | 5 | 小 | ◎ house・EDM・trance | ○ (melodic 寄りなら◎) | 無し (ランブルはプリセットで代用。リバーブの `dry` があれば本式) |
| **deep house** (+ tech house の要素) | 118〜125 (122) | 4 つ打ち + 強いスウィング | 4〜5 | 小 | ◎ house | ◎ | スウィングの一般化 (小)、コードメモリー (任意) |
| **synthwave / outrun** | 100〜118 (110) | 4 つ打ち (ヴァースは 1・3 拍のキックも) | 4 | 小〜中 | △ 上端だけ house と | ◎ | `gate` (ゲートリバーブ、小) |
| **nu-disco / french house** | 115〜124 (120) | 4 つ打ち + スウィング | 3〜4 | 小〜中 | ◎ house・deep house | ◎ | 素材ループの切り貼り感 (crush と phaser で代用) |
| **psytrance** | 138〜146 (142) | 4 つ打ち、KBBB ベース | 4 | 小〜中 | ◎ trance・chiptune | △ (progressive psy 寄りなら○) | フリジアン・ドミナント (任意) |
| progressive house | 122〜128 | 4 つ打ち | 5 | 小 | ◎ | ◎ | 無し。ただし EDM (big room / progressive 寄り) と house の中間で、違いが出しにくい |
| liquid drum and bass | 170〜176 (174) | ブレイクビーツ (2 ステップ) | 4 | 中〜大 | × 相手無し (happy hardcore と同じ速さ) | ◎ | ビートの系統 (中)、ゴーストスネア |
| lo-fi hip hop | 72〜90 (82) | ブーンバップ、スウィング | 3〜4 | 中 | × 相手無し (2 倍で 144〜180) | ◎ | ビートの系統、スウィング、レコードのノイズ・テープの揺れ (小) |
| city pop | 96〜118 (108) | 16 ビートのポップス (ゴースト) | 3〜4 | 中 | △ synthwave と | ◎ | ビートの系統、スラップ風ベース (FM でおおよそ)、カッティング (gtr_mute で代用) |
| UK garage / 2-step | 128〜136 (132) | 2 ステップ (キック抜け)、スウィング 62〜68 % | 3 | 中 | ◎ EDM・techno・trance | ◎ | ビートの系統、強いスウィング、声ネタ (フォルマント、中) |
| dubstep (deep 寄り) | 138〜142 (140) | ハーフタイム | 3〜4 | 中 | ○ trance・psy・chiptune (ビートの形は違う) | △ (brostep は×) | ビートの系統、LFO のレートの段替え (オートメーションで可) |
| future bass | 140〜160 (150) | ハーフタイム + トラップのハット | 3 | 中 | ○ chiptune・euro・trance | ○ | ビートの系統、和音のピッチベンド (中)、声ネタ (フォルマント) |
| happy hardcore / UK hardcore | 165〜175 (170) | 4 つ打ち (歪んだキック) | 3〜4 | 小〜中 | △ DnB と同じ速さ | × | フーバー (プリセットで可)、ピッチを上げた女声 (不可) |
| hardstyle | 150〜158 (155) | 4 つ打ち (歪んで音程のあるキック) | 3 | 中 | ○ euro・chiptune | × | `drive` の種類 (ハードクリップ)、キックの音程の追従 |
| hardcore techno / gabber | 165〜190 (175) | 4 つ打ち (歪んだキックがベースを兼ねる) | 3 | 中 | △ | × | `drive` の種類 |
| ambient / chillout | 70〜100 (拍は薄いか無し) | 無し〜ミュートしたビート | 4 (音) / 2 (仕様) | 中〜大 | × (重ねられない) | ◎ (静かすぎる懸念) | 構成の文法の作り直し、リバーブの `dry` |
| J-core | 170〜190 | 4 つ打ち + ブレイク | 2 | 大 | △ | × | 声ネタ (不可)、ブレイク |
| FM ゲーム音楽 (Mega Drive / OPN 風) | 130〜160 (150) | 4 つ打ちかゲーム風 | 3〜4 | 中 | ◎ chiptune・euro・trance | ○ | FM のフィードバック / 4 オペレータ (中) |

テンポ域の重なり (±3 BPM) を数えると次のとおり。孤立するジャンルの扱いは 7 章の質問 3。

- techno は house・EDM・trance の 3 つと重なり、最も繋ぎやすい。
- DnB・lo-fi・ambient は既存のどのジャンルとも重ならない。

### 3.2 候補ごとの所見

各候補で「そのまま使える」「調整で作れる」「プリセットの追加で作れる」「エンジンの追加が必要」「合成では難しい」に分けた。

#### techno (peak-time / melodic)

- **定番**:
  - テンポ: peak-time 126〜132 (基準 128)、melodic 122〜125。キックは 4 つ打ちで、ブレイクダウンでだけ抜ける。
  - ハット: 8 分 / 16 分の刻みにベロシティの揺れ。ライド: 909 風を 8 分ごとに置き、3/16 のディレイで催眠的にする。
  - クラップ: 2・4 拍に控えめに置く例と、2・4 拍にしないシンコペのスネアの例の両方がある。
  - キック: 短く硬い。ランブル = 長い減衰のキックをリバーブに通し、ハイパス約 50 Hz にしてキックでダッキング (Attack・MusicRadar、どちらも検索結果の要約だけで本文未読)。
  - ベース: サインか鋸歯状波の 16 分で、キックにサイドチェイン。リード: 1〜2 小節の最小限のリフを LFO でフィルタを開閉する。
  - melodic techno: Am–F–C–G、Am–Dm–Em–C、パッド 2〜3 層、ディレイの効いたアルペジオ。
  - 構成: 16 / 32 小節の単位で、8 小節ごとに小さな変化。melodic の例は intro 16 → build 16 → drop 16 → breakdown 16 → climax 16。
- **出典**:
  - [EDMProd](https://www.edmprod.com/how-to-make-techno/)
  - [Beatportal (peak-time)](https://www.beatportal.com/articles/783088-step-by-step-guide-to-producing-techno-peak-time-driving-in-the-style-of-layton-giordani-eli-brown-and-adam-beyer)
  - [Beatportal (melodic)](https://www.beatportal.com/articles/899368-step-by-step-guide-to-creating-a-melodic-house-techno-track-anyma-miss-monique-artbat-stephan-bodzin)
- **そのまま使える**: 4 つ打ちの編曲 (`dance_section`)、ride (DrumKind)、acid、ディレイ (0.75 拍 = 3/16)、ライザー・インパクト、ringmod (金属的な掃引)、サイドチェイン。
- **調整で作れる**:
  - キック: tune −2〜0、decay 0.8 で短く、drive 1.5。
  - フィルタの LFO の周期: `filter.lfo_period: 0.75` で 3/16 のポリメーター。
- **プリセットの追加** (合成方法の案):
  - `techno_rumble`: サイン + LP 150 Hz のノイズ、A 5 ms・D 0.25 s・S 0。主音の 2 オクターブ下を 16 分の `.111` で鳴らし、キックで `duck` 0.9。リバーブを使わないランブルの代用。
  - `techno_bass`: saw + sub 0.5、LP 260 Hz・reso 0.35・env +1.5 oct / 0.12 s、16 分の裏。
  - `techno_stab`: saw × 2 + square の 5 度上 (`osc2_pitch: 7`、ダブテクノの 5 度の和音)、LP 900 Hz、D 0.18 s。ディレイ 0.75 拍のフィードバック 0.5。
  - `techno_drone`: saw × 3 + ノイズの床 0.1、LP 600 Hz、フィルタの LFO 16 拍。
  - `techno_acid`: acid と別の値 (reso 0.8、env +3 oct、glide 0.04)。house・trance の acid との共有を避ける。
  - キット `techno`: 硬く短いキック、暗めのハット、薄いクラップ。新しいキットにせず `drums()` の上書きでもよい。house の作り方に合わせるなら上書き。
- **エンジンの追加**: 必須なし。リバーブの `dry: 0` があれば、本式のランブル (キック → リバーブ → LP → duck) が作れる。
- **合成では難しい**: 無し。
- **再現度** 5 / **作業量** 小。
- **DJ**: house・EDM・trance と重なる。setup はそのままでよい。
- **配信**: peak-time の高域の密度は疲れやすい (推定)。melodic 寄り (クラップ控えめ、パッドとアルペジオ) を既定にする。

#### deep house (+ tech house)

- **定番**:
  - テンポ: 120〜128 (例は 124〜125)、短調が多い。
  - ドラム: 2・4 拍のクラップ、裏のオープンハットは弱く (ベロシティ 83)、スウィングした 16 分のシェイカー。ベースにも同じグルーヴを掛ける。
  - ベース: サブの効いた単純な波形か reese。モノのレガートで、キックの間に置く。
  - コード: m7 系のジャズ的なボイシング (例 Fm–E♭ の 2 小節)、LP 400 Hz のパッド。オルガンのスタブは付点 8 分のディレイ。
  - tech house: 125〜130。短いキック、909 のクローズドハットとシェイカーを裏で重ねる、8 / 16 小節ごとのフィル。
    ローリングベースは saw・LP 約 300 Hz・リリース約 150 ms で、16 分の 1・5・9・12・15 ステップに置き、1〜2 音とピッチベンド。
- **出典**:
  - [NI: deep house](https://www.native-instruments.com/blogs/blog/how-to-make-a-deep-house-track)
  - [EDMProd: classic deep house](https://www.edmprod.com/how-to-make-classic-deep-house/)
  - [NI: tech house](https://www.native-instruments.com/blogs/blog/tech-house)
  - [MusicRadar: tech house groove](https://www.musicradar.com/how-to/tech-house-groove)
  - スウィングの割合 (70〜80 %) は検索結果の要約にあっただけで、本文では確かめられなかった。生成では house より強い 58〜62 % にする (推定)。
- **そのまま使える**: house の編曲・パターン (`stab_off`、`bass_off`、`bass_funk`)・`groove`、rhodes、organ 系、`pad7`。
- **調整で作れる**:
  - スウィング 58〜62 %: `groove` の量の候補をジャンルで変え、ベースにも掛ける。
  - コードの度数を `[1 3 5 7 9]` に (9th)。
- **プリセットの追加**:
  - `deep_stab`: サイン + 1 オクターブ上の矩形波 0.2 + ノイズのクリック、LP 1.1 kHz、D 0.25 s。付点 8 分のディレイ。house_organ と別の値。
  - `deep_sub_bass`: 三角波 + サイン、LP 300 Hz、モノ・glide 0.03、A 5 ms・S 0.8。
  - `tech_roll_bass`: saw、LP 300 Hz・reso 0.3、R 0.15 s、`env2 → pitch −1` で頭を少し下から。
  - `deep_pad`: saw × 4、LP 400 Hz、A 1 s、フィルタの LFO 16 拍。
  - `deep_keys`: rhodes を元に FM 比 14 の鐘を弱く、トレモロ (house の ep と値を変える)。
  - ベースのパターン `bass_tech` (`1:16 . . . 1 . . . 1 . . 1 . . 1 .` = 1・5・9・12・15)。
- **エンジンの追加**: 無し。コードメモリー (形のまま半音で平行移動) は任意で、作曲側の記法の追加 (中)。
- **合成では難しい**: 短い声ネタ (省略してよい)。
- **再現度** 4〜5 / **作業量** 小。**DJ**: house と完全に重なる。**配信**: ◎ (6 ジャンルで最も疲れにくい、推定)。
- **注意**: house との違いが小さいので、別のジャンルにするか house の中の種類にするかを決めてもらう (7 章の質問 1)。

#### synthwave / outrun

- **定番**:
  - テンポ: 遅い曲 80〜118、outrun は 128〜140 (Wikipedia)。Attack の例は 95〜115 でスウィング無し。
  - ドラム (Attack): キックは 1・3 拍と小節最後の 16 分。速いテンポでは 4 つ打ち (EDMProd)。
  - ハット: ストレートな 16 分のクローズにベロシティの揺れ、小節に 1 回オープン、2 小節目の終わりに 32 分のハットのフリック。
  - ゲートリバーブのスネア: ノンリニアのリバーブを強く圧縮してゲートで切る (MusicRadar)。EDMProd はリターンの音量の自動化かサイドチェインで作る。
  - ベース: ストレートで同じ長さ・同じ強さの 16 分でコードのルート、ドラムにサイドチェイン。
  - その他: 4 音の上行アルペジオ + ディレイ、コーラスの掛かった saw のパッド、ブラス風のスタブ、ポルタメントの効いたモノのリードで句末にビブラート、DX7 / FM の音。
  - 和声: 短調の 4 和音のループ、C–G–B♭–F (bVII の色)、アルペジオは add9 / maj7。
  - 構成 (EDMProd): intro 8、verse 16、pre-chorus 8、chorus 16、post-chorus 4 の繰り返し → bridge → 最後の chorus → outro。
- **出典**:
  - [Attack: synthwave drums](https://www.attackmagazine.com/technique/beat-dissected/synthwave-drums/)
  - [EDMProd](https://www.edmprod.com/how-to-make-synthwave/)
  - [MusicRadar: 80s synth track](https://www.musicradar.com/how-to/songwriting-basics-how-to-produce-an-authentic-80s-style-synth-track-in-your-daw)
  - [Wikipedia](https://en.wikipedia.org/wiki/Synthwave)
- **そのまま使える**:
  - 構成: ユーロビートの文法 (`form::euro`。リフ = post-chorus の器楽のフック、A メロ = verse、B メロ = pre-chorus、サビ = chorus) がほぼそのまま歌もの風の構成になる。キメと必ずの転調は外す。
  - 音: 16 分のベース (`bass_roll16` のベロシティを平らにした型)、アルペジオ `arp_up`、chorus、tom (フィル)。
- **調整で作れる**: ヴァースのキックを 1・3 拍 + 最後の 16 分にする。ドロップ・setup は 4 つ打ち。
- **プリセットの追加**:
  - `synth_bass`: saw + square の sub、LP 700 Hz・env +1 oct / 0.08 s、D 0.1 S 0.6。8 分のオクターブ交互も選べる。
  - `synth_lead`: saw + square (`osc2_pitch: 0.08`)、モノ・glide 0.06、遅れて掛かるビブラート (5 Hz ±0.25 半音、delay 0.3 s)。
  - `synth_brass`: saw × 2 + pulse 0.35、フィルタが 60 ms かけて開く。euro_brass と別の値。
  - `synth_pad`: saw × 4・detune 0.12、LP 2 kHz、A 0.3 s + chorus。
  - `synth_arp`: pulse 0.3、D 0.15 s、ディレイ 0.75 拍。
  - `dx_epiano`: FM 比 14 の鐘 + FM 比 1 の胴。rhodes より硬く明るい DX7 の「ガラス」の音。city pop と共有しないよう、city pop 側は値を変える。
  - キット `retro`: LinnDrum 風の短いキック、ゲートリバーブのスネア、シンセタム。
- **エンジンの追加**: `gate` エフェクト (小)。今の部品だけで作るなら、スネアの decay を長くしてリバーブを掛け、スネアのトラックに `tremolo` を…とはいかない (ノートに同期しない)。ゲートが要る。
- **合成では難しい**: 無し (器楽が普通)。
- **再現度** 4 / **作業量** 小〜中。
- **DJ**: 116〜118 なら house (120〜) と ±3 で重なる。それ以外は余韻か切る繋ぎ。
- **配信**: ◎ (中くらいのテンポ・反復・歌が無い。推定)。

#### nu-disco / french house

- **定番**:
  - テンポ: 110〜130 (Wikipedia)、例は 124。
  - ドラム: 4 つ打ち、2・4 拍のスネアとクラップ、各拍の 3 つ目の 16 分 (裏) のクローズドハットを少し早めにしてスウィング。強くシャッフルしたループ的なグルーヴ。nu-disco はドライ (リバーブ少なめ)。
  - フィルタ: フックとドラムを 1 本の LP に通し、約 75 Hz から少しずつ開く。ブレイクダウンは 5〜6 kHz で保ち、ドロップで全開。90〜100 Hz の HP をドロップで外す (NI)。
  - その他: フックにフェイザー / フランジャー (ブレイクで深く)、ループのポンピング、8 分のオクターブ交互のベース、カッティングのギターかエレピ。
  - 構成 (NI): intro 8 → build 8 → full 8 → breakdown 8 → drop 16。
- **出典**:
  - [NI: french house](https://www.native-instruments.com/blogs/blog/french-house-music)
  - [MusicRadar](https://www.musicradar.com/how-to/how-to-produce-a-funky-french-house-track)
  - [Splice: filter house](https://splice.com/blog/filter-house-history-ingredients-techniques)
  - [UJAM: nu-disco](https://ujam.com/tutorials/the-ultimate-guide-to-nu-disco)
  - [Wikipedia](https://en.wikipedia.org/wiki/French_house)
- **そのまま使える**:
  - house の編曲、`groove`、`bass_oct`。
  - フィルタオープン型のイントロ (`IntroKind::FilterOpen`) と、マスターの `filter` のオートメーション。
  - gtr_mute / gtr_clean (カッティング)、wurli、string_stac、phaser / flanger。
- **調整で作れる**: 「ループ」の扱い。コード + ベースの小節を 2〜4 小節の塊で繰り返し、チェーンを `crush` (bits 10、downsample 2) → `phaser` → LP のオートメーションにする。これでサンプル素材の切り貼りの質感に寄せる (Splice もビットクラッシュとレコード風の劣化を勧めている)。
- **プリセットの追加**:
  - `disco_bass`: 矩形波 + 閉じていくフィルタエンベロープ (LP 500 Hz・env +2 oct / 0.1 s)、跳ねる 8 分のオクターブ。
  - `disco_strings`: string_stac と別の値 (saw × 4、A 10 ms、ヒット感のある短い減衰)。
  - `filter_loop`: 上の「ループ」用のトラックの組 (音源は既存の鍵盤)。
  - `talk_lead`: saw → BP 1.2 kHz・reso 0.5 に `env2 → cutoff` で「ワウ」とうなる (トークボックス・ボコーダーの代用)。フォルマントフィルタがあればそちらにする。
- **エンジンの追加**: 無し。フォルマントがあればリードの質が上がる。
- **合成では難しい**: 2〜4 小節のディスコ / ファンクの素材ループそのもの、声。
- **再現度** 3〜4 / **作業量** 小〜中。**DJ**: house・deep house と重なる。**配信**: ◎ (明るく軽い。推定)。

#### psytrance

- **定番**:
  - テンポ: 138〜148 (Bonedo)、full-on 140〜148、dark 150 以上 (Wikipedia)。
  - キック: 速いピッチダウンのサインで、8 分以内の長さ。トランジェントの直後に音量を落として 200〜600 Hz の「木の音」を削り、頭にクリックを重ねる。
  - ベース (KBBB): キックの後に 16 分のベースを 3 つ、1 つ目を弱く。音は saw のプラックで、LP をほぼ全開から数 ms で閉じる。減衰は 100 ms 強 (KVR の掲示板)。
  - ベースの種類: progressive psy は裏打ち、3 連もある。
  - ドラム: 2・4 拍のスネア / クラップ。盛り上がる所はキックの間の 8 分にオープンハット、落ち着いた所はクローズドハット。16 小節ごとにクラッシュ。
  - 和声: フリジアン、フリジアン・ドミナント、短調。旋律は 1 つの音高を繰り返してリズムと強弱で変える (掲示板の情報で信頼度は低い)。
  - 構成: 16 / 32 小節の区切り、4〜8 小節ごとに要素を足す。ブレイクダウンは 30 秒〜1 分以上。
- **出典**:
  - [Bonedo (1)](https://www.bonedo.de/artikel/psytrance-produzieren-workshop-1-kick-bass-percussion/)
  - [Bonedo (2)](https://www.bonedo.de/artikel/psytrance-produzieren-beats-arrangement-sounddesign/)
  - [Wikipedia](https://en.wikipedia.org/wiki/Psychedelic_trance)
  - [KVR](https://www.kvraudio.com/forum/viewtopic.php?p=7177239)
- **そのまま使える**:
  - `bass_roll` (`.111`、2・3 発目を弱く。Bonedo は 1 発目を弱くするので、ベロシティを逆にした型を足す)。
  - フリジアン (今は明るさ「とても暗い」のトランス・EDM だけ)、`progs` のフリジアン終止、acid、ディレイ。
- **調整で作れる**: ペダル進行 (i を 8〜16 小節。[genres.md](genres.md) 2.3 の「サイは i のペダル 1 発」)、クラッシュを 16 小節ごとに置く。
- **プリセットの追加**:
  - `psy_bass`: saw、LP 100 Hz + env +5 oct / D 40 ms、A 0・D 0.1 s・S 0、モノ。sub 無し。
  - `psy_acid`: reso 0.85、env +3.5 oct、glide 0.05。
  - `psy_fm`: FM 比 1.5、変調指数を env2 (D 0.15 s) で 6 → 0 に (「グワッ」とうなるシーケンス)。
  - キット `psy`: 掃引が速く短いキック (decay 0.45、クリック多め)。
- **エンジンの追加**: 任意で `Scale::PhrygianDominant` (スケールの表・明るさスコア・度数の綴り。中)。
- **合成では難しい**: 映画の台詞のサンプル (省略してよい)。
- **再現度** 4 / **作業量** 小〜中。**DJ**: trance・chiptune と重なる。
- **配信**: △。速い 16 分のベースは長時間だと疲れる (推定)。progressive psy (136〜140、裏打ちベース) の割合を多めにする。

#### progressive house

- 122〜128 (典型 125)。4 つ打ち、裏のハット、2・4 拍のクラップ。
- ベースは 3+3+2 のシンコペで、深いサイドチェイン。メジャーの三和音のプラック、長い音の 16 分アルペジオ + 深いディレイ、1 小節 1 音のパッド。
- 出典: [EDMProd](https://www.edmprod.com/how-to-make-progressive-house/)、[NI](https://www.native-instruments.com/blogs/blog/progressive-house)。
- 既存の EDM (big room / progressive house 寄り) と house の部品でほぼ全部作れる (再現度 5、作業量 小)。ただし既存のジャンルと聞き分けにくい。
- 足すなら、EDM のうち progressive 寄りの曲を別ジャンルに分ける形になる (7 章の質問 1 と同じ論点)。

#### liquid drum and bass

- **定番**:
  - テンポ: 165〜175 (最も多いのは 174)。
  - ドラム: 2 ステップ (キックは 16 分の 1 と 11 = 1.3.3、スネアは 2・4 拍)。ゴーストは −6〜−12 dB、4 小節に 1 回 2.4 と 3.2 にゴーストスネア。
  - ハット・質感: 8 分のハット、シェイカーのループ、ハイパスしたブレイクの重ね。
  - ベース: liquid は PWM / 矩形波のサブ。16 小節ごとに最後の 2 拍はベースを止める。
  - 上物: 長いリリースのパッド、Rhodes、ベルの対旋律 (1/4 ディレイ)。
  - 和声: 短調 (F minor が最多)。Am9・Cmaj7・Em7 など拡張和音を 1 小節 1 和音、E メジャーで持ち上げる。
  - 構成: 16 小節単位 (intro → build → drop A/B/C 16 → outro 16)。
- **出典**:
  - [EDMProd](https://www.edmprod.com/how-to-make-liquid-drum-and-bass/)
  - [MusicRadar: grooves](https://www.musicradar.com/how-to/how-to-program-6-different-jungle-and-drum-n-bass-grooves)
  - [MusicRadar: chords](https://www.musicradar.com/how-to/how-to-create-uplifting-liquid-dnb-chords)
  - [Wikipedia](https://en.wikipedia.org/wiki/Drum_and_bass)
- **そのまま使える**: reese、rhodes、soft_piano、string_legato、パッド、fm_bell、ディレイ・リバーブ。
- **プリセットの追加**:
  - `dnb_sub`: pulse 0.35 + sine、LP 180 Hz、モノ・glide 0.02。
  - キット `dnb`: 硬く短いキック、明るいスネア (tone 0.7、decay 0.6) + 小音量のゴースト用スネア。
- **作曲側の追加**: ビートの系統 (4.2)。ブレイクのパターン (2 ステップ + ゴースト + 16 分のシェイカー / ライド) を 6〜8 種。
- **合成では難しい**: アーメン / Think ブレイクそのもの。ノイズのスネア + ゴーストの打ち込みで「らしさ」は出せる (推定)。
- **再現度** 4 / **作業量** 中〜大 (ビートの系統を作るのが本体)。
- **DJ**:
  - 拍を重ねる相手が今はいない。happy hardcore (170) は同じ速さだが、文化的にはあまり混ぜない (推定)。
  - ハーフタイム (85〜87) の lo-fi とは、`dj.rs` の倍テンポの対応 (`m = 2`) で拍は合う。ただし `next_genre` は倍テンポを見ていない。
  - setup はブレイク + 主音のサブにする。
- **配信**: ◎ (liquid。ハットを薄くする。推定)。

#### lo-fi hip hop

- **定番**:
  - テンポ: 60〜90 (Splice・NI)、70〜100 (EDMProd)。
  - ドラム: クオンタイズしない (ハットを前後にずらし、バックビートは固定)。スネアは 2・4 拍、キックはコードのリズムに沿って 2 つ目が裏に来ることが多い。8 分のクローズドハット、小節末のオープン、ゴーストは少し遅らせる。
  - 音: 柔らかいキック、緩いスネア、アコースティック風のハット。ドラムのバスは LP 3〜12 kHz + サチュレーション。
  - ベース: サインの軽いサチュレーションで、シンコペとオクターブ跳躍。ベース無しの曲もある。
  - 鍵盤: Rhodes / Wurlitzer。テープの揺れ (控えめに)。
  - 効果: レコードのノイズ・ヒス・ハム・揺れ・ビットクラッシュ・高域のロールオフ。
  - 和声: 7th 以上、ii–V–I (Dm7–G7–Cmaj7–Cmaj7)、中音域の密集で動きの少ないボイシング。2 和音のループも多い。
  - 旋律と構成: 単純な反復の動機 + 隙間を埋める対旋律。4 / 8 小節のループに要素を 1 つずつ足し引き。1 曲 1〜3 分。
- **出典**:
  - [EDMProd](https://www.edmprod.com/lofi-hip-hop/)
  - [Splice](https://splice.com/blog/how-to-make-lofi-music/)
  - [NI](https://www.native-instruments.com/blogs/blog/lo-fi-hip-hop-beats)
  - [Mixed In Key](https://mixedinkey.com/captain-plugins/wiki/how-to-make-lofi-hip-hop/)
  - スウィングの割合は弱い出典だけ (50〜60 %)。生成では 56〜62 % にする (推定)。
- **そのまま使える**: rhodes, wurli, soft_piano, `crush`, `eq` の lp, chorus の mix 1 (ピッチの揺れだけ = テープの揺れの代用), sub_bass, `groove`。
- **プリセットの追加**:
  - `lofi_keys`: rhodes を暗く、`lfo1 → pitch` 0.08 半音・0.4 Hz。
  - `lofi_bass`: サイン + drive 1.3、LP 400 Hz。
  - キット `lofi`: 柔らかいキック、ノイズ多めの緩いスネア、短く暗いハット。全体を LP 6 kHz に。
- **エンジンの追加**: レコードのノイズ (ノイズの床 + まばらなパチパチ。新しい DrumKind `crackle` を全体に 1 音で置くか、fx の `vinyl`。小)。
- **作曲側の追加**: ビートの系統、ハットの前後のずれ (ノートごとの微小なタイミング。今は clip の書き換えで書ける)。
- **合成では難しい**: ジャズのコードのサンプルを切り貼りした質感、台詞。
- **再現度** 3〜4 / **作業量** 中。**DJ**: 重ねる相手は無い。余韻か切る繋ぎにする (プレイリストも普通はビートを合わせない。推定)。**配信**: ◎。
- **仕様とのずれ**:
  - 82 BPM では 1 小節 2.9 秒で、setup 8 小節 = 23 秒がドラムだけになる。曲は 2:00 = 41 小節から作れる。
  - 「最後のドロップが最も厚い」は、最後の主題に対旋律と pad2 を足して満たす。

#### city pop

- **定番**:
  - テンポ: 信頼できる出典が見つからなかった (推定 90〜120)。
  - ドラム: 締まっているが自然でドライ、ハードクオンタイズしない。LinnDrum / LM-1 / TR-808。
  - 音: DX7 のベースとエレピ (ガラスのような鐘の音)、Rhodes + フェイザー、ブラスのセクションと変わり目のホーンのスタブ。
  - 和声: maj7・dim・sus4、ii–V–I、裏コード、IV–V–iii–vi (王道進行)。丸サ進行 IVM7–III7–vim7 (–vm7–I7) は 2 つ目の和音で一瞬転調し、ペンタトニックの旋律に合う。
- **出典**:
  - [Wikipedia: City pop](https://en.wikipedia.org/wiki/City_pop)
  - [Babyaudio](https://babyaud.io/blog/what-is-city-pop)
  - [Gearnews](https://www.gearnews.com/synths-of-city-pop-synth/)
  - [nippon.com (丸サ進行)](https://www.nippon.com/ja/japan-topics/g01096/)
  - [flat.io](https://blog.flat.io/jpop-anime-chord-progressions/)
  - [Wikipedia: 王道進行](https://en.wikipedia.org/wiki/Royal_road_progression)
  - スラップベースの作り方は出典が無い (推定)。
- **そのまま使える**:
  - ユーロビートの A / B / サビの構成の文法 (キメと必ずの転調を外す)。
  - 王道進行 (euro に既にある `4 | 5 | 3 | 6`)、セカンダリードミナント (III7 は彩りの候補にある)。
  - rhodes, wurli, gtr_clean / gtr_mute, string_legato, ブラス系, フェイザー。
- **プリセットの追加**:
  - `pop_slap_bass`: FM 比 1、変調指数を env2 (A 1 ms・D 40 ms) とベロシティで深く + ノイズ 15 ms、D 0.3・S 0.2。オクターブのはじき。
  - `city_epiano`: dx_epiano と別の値。
  - `city_brass`: saw × 3、フィルタが 30 ms で開く短いスタブ。
- **作曲側の追加**: ビートの系統 (16 ビート + ゴーストスネア + シンコペのキック)、丸サ進行を進行の候補に (`4(7) | 3(7) | 6(7) | 5(7) 1(7)`。III7・I7 は非ダイアトニックなので `harmony` の数え方と上限 (非ダイアトニック ≤ 0.12) に注意)。
- **合成では難しい**: 歌、生のギター・ホーン (合成の代用で「それっぽい」まで)。
- **再現度** 3〜4 / **作業量** 中。**DJ**: synthwave と一部重なる。**配信**: ◎ (旋律を中低域に抑える。推定)。

#### UK garage / 2-step

- **定番**:
  - テンポ: 124〜132 (Attack)、約 130 (Wikipedia)。
  - スウィング: MPC16 の 68 / 69 (Attack)。MusicRadar は Logic の 50〜60 %。
  - ドラム: キックは 1 拍目と 3 拍目の裏 (1.3.3) + 2 小節目の頭に 2 発で、規則的に打たず抜ける。クラップかリムは 2・4 拍。クローズドハットは鋭い裏を避け (避けないとハウスに寄る)、裏はカバサかオープンハット。
  - ベース: オクターブ下の矩形波にリングモジュレーション + レゾナンスの効いたフィルタエンベロープ + 真空管風の歪み + 2 オクターブ下のサイン (MusicRadar)。
  - 構成: 8 小節ごとのクラッシュとドロップアウト。
- **出典**:
  - [Attack: UK garage](https://www.attackmagazine.com/technique/beat-dissected/uk-garage/)
  - [Attack: 2-step](https://www.attackmagazine.com/technique/beat-dissected/create-syncopated-2-step-grooves-like-a-pirate/)
  - [MusicRadar](https://musicradar.com/how-to/uk-garage-tutorial)
  - [Wikipedia](https://en.wikipedia.org/wiki/2-step_garage)
- **そのまま使える**: ringmod、drive、sub_bass、rim、organ 系、`groove` (量を広げれば)。
- **作曲側の追加**: ビートの系統 (キックの抜けた 2 ステップ)、64〜68 % のスウィング (キック・スネアにも掛ける)。
- **合成では難しい**: 切り貼りしてピッチを変えた R&B の声。ジャンルの核なので、フォルマント (中) の「オー / アー」の短い音で一部を補う程度。
- **再現度** 3 / **作業量** 中。**DJ**: EDM・techno・trance と重なる (ビートの形は違う)。**配信**: ◎。

#### dubstep (deep / 初期寄り)

- **定番**:
  - テンポ: 約 140 (132〜142)。ハーフタイムで、3 拍目にスネア。
  - ドラム: 1 拍目のキック + 裏の「怠けた」キック。ハット・リムは通常の速さでシャッフル (3 連のグリッドも)。
  - ワブル: 1 オクターブ違いのサイン 2 本を自己発振気味の LP に入れ、テンポ同期の LFO でカットオフを揺らす (SOS)。
  - 和声と構成: 短調・フリジアン・三全音、まばらなパッド。ドロップは 16 / 32 小節目の後。
- **出典**:
  - [SOS: dubstep basics](https://www.soundonsound.com/techniques/dubstep-basics)
  - [EDMProd](https://www.edmprod.com/how-to-make-dubstep/)
  - [Wikipedia](https://en.wikipedia.org/wiki/Dubstep)
- **そのまま使える**:
  - フィルタの LFO (`filter.lfo_period`、`lfo_depth`)。周期は小節ごとのオートメーションで 2 → 1 → 0.5 → 1/3 拍と段替えできる (`FilterParams` は `set_param` で書ける)。
  - reese、drive、ハーフタイムのパターン (`downbeat` / `on3`)。
- **作曲側の追加**: ビートの系統 (ハーフタイムを曲の主にする)。
- **合成では難しい**: レゲエ / ダブの声・MC。
- **再現度** 3〜4 / **作業量** 中。
- **DJ**: trance・psy・chiptune と同じ拍のグリッド。4 つ打ちとハーフタイムを重ねると低域の形がずれるが、8 小節の繋ぎは中間点で低域を入れ替えるので実害は小さい (推定)。
- **配信**: △。中域のワブルは疲れ、声を隠す (推定)。LFO の深さとカットオフの範囲を抑える。

#### future bass

- **定番**:
  - テンポ: 130〜175 (典型 145〜160)、ハーフタイム。
  - ドラム: 1 拍目のキック、3 拍目のスネア + クラップ。ハットは 1 つおきに 3 dB 弱く、2 小節おきにトラップのハットのフィル (スネアに重ねない)。
  - コード: 16 ボイスの saw × 2 (1 オクターブ違い) に、発音の頭で上向きの速いピッチエンベロープ。キックとスネアでダッキング (Loopmasters)。
  - コードの揺れ: フィルタか音量のワブル (Wikipedia)。
  - 和声: 「ジャジーな」進行 (maj7 / 9 / 11 は二次的な出典だけ)。
  - 声: ボーカルチョップ・ボコーダーが特徴 (Wikipedia)。
- **出典**:
  - [EDMProd](https://www.edmprod.com/how-to-make-future-bass/)
  - [Loopmasters](https://loopmasters.com/articles/4372-How-To-Make-A-Future-Bass-Drop-A-Future-Bass-Production-Tutorial)
  - [Wikipedia](https://en.wikipedia.org/wiki/Future_bass)
- **そのまま使える**: supersaw (ユニゾン 16 まで)、`env2 → pitch` (頭のしゃくり)、`duck` (キックとスネアの両方を source にするには 2 段)、tremolo (1/8・1/16 の音量ワブル)、3 連のハットのロール (記法の `16t`)。
- **エンジンの追加**: 和音のピッチベンド (コードの変わり目で全ボイスが滑る。中)、フォルマント (声ネタの代用。中)。
- **負荷**: ユニゾン 16 × 2 × 和音 4〜5 音は描画の負荷が大きい。ユニゾン 7 程度に抑える (描画は曲の長さの 1/15 以内が条件)。
- **再現度** 3 / **作業量** 中。**DJ**: chiptune・euro・trance と重なる。**配信**: ○ (サイドチェインの深さとワブルを控えめに。推定)。

#### happy hardcore / UK hardcore

- **定番**:
  - テンポ: 約 170 (165〜180)。
  - ドラム: 歪んだ 909 の 4 つ打ちに約 100 Hz のきれいなキックを重ねる。裏のオープンハット、2 発目ごとの裏のクラップ。
  - リード: フーバー / デチューンした saw か pulse、モノのポルタメント 0.1 秒。
  - ピアノ: M1 のピアノのスタブを 8 分・16 分で 2 オクターブ以上にわたって。
  - 和声: 長調。ピッチを上げた女声が核。
- **出典**:
  - [MusicRadar: 24 tips](https://www.musicradar.com/tuition/tech/24-happy-hardcore-tips-33701)
  - [MusicRadar: rave piano](https://musicradar.com/how-to/how-to-make-90s-rave-style-piano-chords)
  - [Wikipedia](https://en.wikipedia.org/wiki/Happy_hardcore)
- **部品の当て**: house_piano 系 (値を変える)、supersaw、`env2 → pitch` のフーバーのピッチダイブ、drive。
- **再現度** 3〜4 / **作業量** 小〜中 (4 つ打ち)。**DJ**: DnB と同じ速さ。**配信**: × (170 の 4 つ打ちと明るいリードは疲れる。推定)。

#### hardstyle

- **定番**:
  - テンポ: 150〜160。
  - キック: 909 から EQ → 歪みを何段も重ね、500 Hz〜1 kHz を持ち上げる。アタックと尾に分け、尾を主音に合わせてメロディに沿って音程を変える (NI・EDMProd)。
  - ドロップ: キックがほぼ全部を担う。2 小節目の終わりに 3 連の 8 分、4 小節目の終わりに 8 分のフィル。
  - リード: 歪ませた supersaw。
- **出典**:
  - [NI](https://www.native-instruments.com/blogs/blog/hardstyle-music)
  - [EDMProd](https://www.edmprod.com/how-to-make-hardstyle/)
  - [Wikipedia](https://en.wikipedia.org/wiki/Hardstyle)
- **エンジンの追加**: `drive` の波形 (ハードクリップ・非対称)。キックの尾の音程を譜面の音高に追従させる (今のキックは `tune` 固定で、bigroom はトラックの tune を主音に合わせている。ノートごとの音程は中)。
- **再現度** 3 / **作業量** 中。**DJ**: euro・chiptune と重なる。**配信**: × (推定)。

#### hardcore techno / gabber

- **定番**:
  - テンポ: 140〜190 (今の mainstream hardcore は 160〜180)。
  - キック: サインが矩形に近づくまで歪ませ、音程のある長い減衰にする。ベースを兼ね、ベースラインに沿って音程を変える。
  - 上物: 裏のオープンハット、Alpha Juno のフーバー。
- **出典**:
  - [Wikipedia: Gabber](https://en.wikipedia.org/wiki/Gabber)
  - [Wikipedia: Mainstream hardcore](https://en.wikipedia.org/wiki/Mainstream_hardcore)
  - [Hardcore Overdogs](https://thehardcoreoverdogs.blogspot.com/2024/08/production-tutorial-how-to-create-90s.html)
  - 構成の出典は見つからなかった。
- **エンジンの追加**: hardstyle と同じ。
- **再現度** 3 / **作業量** 中。**配信**: × (疲れる・声を隠す・攻撃的。推定)。

#### ambient / chillout

- **定番**:
  - テンポ: chill-out は 120 BPM 未満のゆったりしたグルーヴ (Wikipedia)。ambient は拍が無くてもよく、ディレイの反復で拍を示す (Splice)。
  - 音: 1 音か数音のドローンにパッドを重ね、時間をかけて拡張音を足す。カットオフに遅く浅い LFO。長いホール / 教会のリバーブ (wet 多め)、帰還の多いディレイ。
  - 構成: ヴァース / サビは無く、層を足して変化させて抜く。
- **出典**:
  - [Splice](https://splice.com/blog/how-to-make-ambient-music/)
  - [MusicRadar: 26 ambient tips](https://www.musicradar.com/tuition/tech/26-essential-ambient-production-tips)
  - [Wikipedia: Chill-out](https://en.wikipedia.org/wiki/Chill-out_music)
- **部品**: パッド 8 種・wind_chime・reverb・delay・ノイズ (雨や風の代用) で音は揃う (再現度 4)。
- **仕様とのずれ**: 大きい (8 章)。

#### J-core / FM ゲーム音楽

- **J-core**:
  - クラブでは約 180、初期は 200 以上。曲中のテンポ変化が多い。
  - 執拗なキックとブレイク、早回しのチップチューン風の旋律。アニメ・ゲーム・ボーカロイドの声ネタが中心。
  - 出典: [RBMA](https://daily.redbullmusicacademy.com/2015/01/j-core-feature)、[Wikipedia](https://en.wikipedia.org/wiki/J-core)
  - 声ネタが核なので再現度 2。
- **FM ゲーム音楽** (Mega Drive / YM2612 風):
  - 音源の仕様: 6 チャンネル × 4 オペレータ、8 アルゴリズム、フィードバック。6 チャンネル目は PCM のドラム (Wikipedia)。
  - 音色の例 (MusicRadar): リードはアルゴリズム 5・OP1 比 2.0・フィードバック 7、ベースは OP1 比 0.5・フィードバック 6・速い減衰。
  - 出典: [Wikipedia: YM2612](https://en.wikipedia.org/wiki/Yamaha_YM2612)、[MusicRadar](https://musicradar.com/tutorials/how-to-get-this-classic-sega-inspired-synth-for-free-and-use-it-to-create-next-level-chiptune-sounds)
  - 今の 2 オペレータ FM でも、ベース・ブラス・ベルはそれらしくなる。リードの「ギラッ」とした音はフィードバックが要る (中)。
  - チップチューンの構成 (主題 A / B) とメロディの語法をそのまま使える。配信 (ゲーム配信) との相性は良い。

---

## 4. 推奨する追加の順番と実装計画

### 4.1 順番と理由

| 順 | ジャンル | 理由 |
|---|---|---|
| 1 | **techno** | 既存の部品だけで作れる (再現度 5、エンジンの変更なし)。テンポが house・EDM・trance の 3 つと重なり、DJ の繋ぎが最も自然。ジャンル追加の手順 (6 章の整理を含む) を確かめる最初の 1 件に向く |
| 2 | **deep house** | house の部品・`groove` の延長で作れる。配信 BGM に最も向く。スウィングの一般化 (小) はここで作り、後の UKG・lo-fi・nu-disco でも使う |
| 3 | **synthwave / outrun** | 配信向きで、既存の 5 ジャンルと音の距離が大きい (新鮮さ)。構成はユーロビートの文法を流用できる。`gate` (小) を足す |
| 4 | **nu-disco / french house** | 4 つ打ち・スウィング・既存のギターとマスターのフィルタで作れる。明るく配信向き |
| 5 | **psytrance** | KBBB のベースとフリジアンが既にある。トランスとの繋ぎが自然。疲れやすいので progressive psy 寄りにする |

6 番目以降は、4 つ打ちでない編曲の系統を作ってから (6 章・5 章の 2)、**liquid DnB → lo-fi hip hop → city pop → UK garage → dubstep → future bass** の順にする。
理由:

- liquid DnB と lo-fi は配信向きで、音源が既存 (rhodes・reese・パッド) で揃う。
- city pop は和声の作業が多い。
- UKG と future bass は声ネタの代用が要る。

### 4.2 共通の前提作業

- **R0 (整理、6 章)**: ジャンルの一覧を 1 か所にし、`Family` を作る。techno の前に 1 回だけ行う。
- **R1 (スウィングの一般化)**: `sound::groove` のジャンルの判定を、ジャンルごとの表 `swing(g) -> Option<(&[f64], &[&str])>` (量の候補・掛けるトラック) にする。deep house の前に。
- **R2 (`gate` エフェクト)**: `fx.rs` に `gate { threshold, hold (ms), release (ms), source }` を足す。source を書くとそのトラックのノート頭で開く。synthwave の前に。

### 4.3 techno (実装済み。実際の値は 0 章と genres.md 5b 章)

| 項目 | 計画 |
|---|---|
| テンポ | 124〜132 (中央 128)。melodic 寄りの曲 (6 割) は 124〜128 寄り、peak-time (4 割) は 128〜132 寄り (種類は曲ごとにシードで選ぶ) |
| ドラム | キック 4 つ打ち (キット `techno` 相当の上書き: tune −2〜0・decay 0.8・drive 1.5)。ハットは 16 分 (ドロップ) / 8 分 (ヴァース)、ライドは 8 分の裏 + ディレイ 0.75 拍。クラップは melodic で 2・4 拍控えめ、peak-time で 2 小節周期のシンコペ (`.:16 . . . x . . . . . x . . . . .` 等)。パーカッションはリム・タムの 3/16 の周期 |
| ベース | `techno_bass` (16 分の裏 `.:16 1 . 1` 系)。曲の 4 割は `techno_acid` (`bass_acid` のパターン)。`techno_rumble` を sub トラックの代わりに (キックの後の 16 分 3 つ、duck 0.9) |
| コード | `techno_stab` (5 度の和音 `[1 5 8]`、ディレイ 0.75 拍のフィードバック 0.5) を 2 小節に 1〜2 発。melodic は `techno_drone` (LP 600 Hz、ビルドで 300 → 3000 Hz) |
| リード | 1〜2 小節のリフ (新しい `Style` TECHNO)。リフの音色は `techno_stab` の単音か acid。melodic は `techno_pluck` (saw + triangle、D 0.18) のアルペジオ + ディレイ |
| 構成 | `form::dance` を使う。カーブは Two 0.35 / Epic 0.35 / Three 0.2 / Rising 0.1、イントロ 16 を多めに、ブレイク 16 / 32 |
| 和声 | minor 0.55 / dorian 0.25 / phrygian 0.2 (明るさの設定で phrygian を「暗い」側だけに)。進行は i–VI–III–VII、i–iv–v–i、ペダル (i を 4 小節 → VI を 4 小節)。コードは 2 小節に 1 つ。彩りは少なく (n_hook の確率 0.3)、転調は 10 % |
| メロディ (`TECHNO`) | 音数 2〜5 / 小節、bars 1〜2、strong [0, 8]、max_leap 4、音域 −2〜5、p_repeat 0.35、figures Pedal 0.45 / Repeat 0.3 / Line 0.25、pickup 0.25 |
| DJ | Overlap (house・EDM・trance)。setup は既存の `dance_setup` (キック + 8 分のハット + 主音の 16 分の裏) |
| 検査 (`peaktime_shape`) | テンポ 124〜132。ドロップの全拍にキック ≥ 95 %。リードの 1 小節の音数の中央値 ≤ 5。リフの 1 小節の音高の種類 ≤ 4。ライドかランブルのトラックがある。コードの変わる間隔の中央値 ≥ 2 小節。明るさスコアが house より低い (平均)。共有 0 (`timbre_report`) |
| 触るファイル | `score.rs` (enum), `compose.rs` (`bpm_range`・`scales`・`mood_scales`・`progs`・`plan` の各表・`compose_melody` の腕・`master_volume`), `form.rs`, `rhythm.rs`, `harmony.rs`, `inversion.rs`, `ending.rs`, `transition.rs`, `title.rs` (テーマ: cyber 2.5 / city 1.5 / space 1.0), `sound.rs`, `melody.rs`, `synth.rs` (プリセット 5〜6), `ui.rs`, `main.rs`, テスト (`tests/sound.rs` に `peaktime_shape`), 文書 (genres / README / metrics / sound_design), `examples/gen_peaktime.yaml` |
| 作業の分割 | (a) 骨格: enum・コンパイラの指す腕・表・`Style`・進行・構成 (音は仮に trance の音源)。(b) 音: プリセットと `sound.rs`・`genre_sound_report` で計測・`peaktime_shape`。(c) 文書と見本。1 人で (a)→(b)→(c) を 1 回で終えられる大きさ。並べて進めるなら (a) の後に (b) と (c) |

### 4.4 deep house

| 項目 | 計画 |
|---|---|
| テンポ | 118〜125 (中央 122)。曲の 3 割を tech house 寄り (124〜125、短いキック、`bass_tech`) にする |
| ドラム | 4 つ打ち (キックは house より短く柔らかい上書き)。クラップ 2・4 拍 (2 枚重ね = 既存の house のクラップの値を変える)。裏のオープンハットを弱く (ベロシティ 65〜85)。シェイカー 16 分。スウィング 58〜62 % をハット・シェイカー・ベースに (R1) |
| ベース | `deep_sub_bass` (レガート、キックの間)、`tech_roll_bass` + `bass_tech`、時々 reese (長い音のパターンのとき) |
| コード | `deep_stab` で m7 / m9 (`[1 3 5 7 9]`) を `stab_off`。`deep_pad` (LP 400 Hz) をほぼ常に。ヴァースは `deep_keys` |
| リード | 主旋律は控えめ。HOUSE の `Style` を元にした DEEP (音数 3〜6、音域 −2〜5、p_repeat 0.3) で、鍵盤 (deep_keys) かオルガンのスタブの最上声。ドロップの lead2 は無し (薄く保つ) |
| 構成 | `form::dance`。ハウスと同じくブレイク必須。ドロップは 8 小節ごとに要素を入れ替える (NI の例: 9 小節目にオルガン、17 小節目にリード) |
| 和声 | minor 0.4 / dorian 0.4 / major 0.2。進行は i7–iv7 (各 2 小節)、i7–VII7、ii7–V7–Imaj7–vi7。転調はしない (0 %) |
| DJ | house と完全に重なる。重ねる繋ぎで house ↔ deep house の行き来が増える |
| 検査 (`deep_house_shape`) | スウィング 58〜62 % (ハット・シェイカー・ベース)。キック・クラップはストレート。コードの 7th 以上の割合 ≥ 0.8。ドロップのトラック数 ≤ house の平均。リバーブ ≤ 0.75。共有 0 |
| 触るファイル | techno と同じ + `sound::groove` (R1) |
| 作業の分割 | R1 → (a) 骨格 → (b) 音 → (c) 文書 |

### 4.5 synthwave / outrun

| 項目 | 計画 |
|---|---|
| テンポ | 100〜118 (中央 110)。ドロップ (サビ) と setup は 4 つ打ち。A メロは 1・3 拍のキック + 最後の 16 分 (`x:16 . . . . . . . x . . . . . . x`)、スネアは 2・4 拍 |
| ドラム | キット `retro` (短いキック、ゲートリバーブのスネア = snare → reverb (size 0.9, mix 0.6) → `gate` (hold 180 ms、snare のノートで開く))、ストレートの 16 分のクローズドハット + 小節に 1 回オープン、2 小節目の終わりに 32 分のフリック、シンセタムのフィル |
| ベース | `synth_bass` の 16 分 (同じ強さ。新しいパターン `bass_16_even`) か 8 分のオクターブ (`bass_oct`)。サイドチェイン |
| コード | `synth_pad` (コーラス)、`synth_brass` のスタブ (サビの頭・変わり目)、`synth_arp` の 4 音の上行 (add9 = `[1 3 5 9]`) + ディレイ 0.75 拍 |
| リード | `synth_lead` (モノ・グライド、句末の長い音にディレイビブラート)。メロディは EURO_SABI を元にした SYNTHWAVE (8 分と 4 分主体、音数 3〜7) |
| 構成 | `form::euro` を元にした文法: setup → intro 8 → (リフ = 器楽のフック 8) → A 16 (8 × 2) → B 8 → サビ 16 → リフ 4〜8 → A → B → サビ → (C 8 / 落ちサビ) → サビ → アウトロ。キメは無し、転調は 25 % |
| 和声 | minor 0.6 / major 0.25 / mixolydian 0.15。進行は i–VI–III–VII、i–VII–VI–VII、I–V–bVII–IV (mixolydian)。サビの答えは主和音へ |
| DJ | 116〜118 のときだけ house と重なる。多くは余韻か切る繋ぎ |
| 検査 (`synthwave_shape`) | テンポ 100〜118。ハットはストレート (50 %)。スネアにゲート (余韻が 300 ms 以内で −40 dB)。ベースの 16 分の強さが均一 (ばらつき ≤ 5)。リードがモノでグライドあり。A メロにキックの無い拍がある |
| 触るファイル | techno と同じ + `fx.rs` (`gate`、R2) + `form.rs` (euro の文法の共通化) |
| 作業の分割 | R2 (エンジン、テスト付き) → (a) 骨格 (euro の文法を引数で切り替え) → (b) 音 → (c) 文書。R2 は別の人が先に進められる |

### 4.6 nu-disco / french house

| 項目 | 計画 |
|---|---|
| テンポ | 115〜124 (中央 120) |
| ドラム | 4 つ打ち、2・4 拍のスネア + クラップ、16 分のクローズドハット (裏のアクセント)、スウィング 54〜58 % (R1)、ドライ (リバーブ少なめ) |
| ベース | `disco_bass` の 8 分のオクターブ (`bass_oct`)、時々 `bass_funk` |
| コード | ギター (gtr_mute の 16 分のカッティング)・wurli・`disco_strings` のスタブ。曲の半分は「フィルタループ」: コード + ベースの 2 小節を `crush` → `phaser` → LP に通し、マスターの LP を intro で 75 Hz → 開く、ブレイクで 5〜6 kHz に保つ |
| リード | `talk_lead` (BP のワウ)。メロディは HOUSE の `Style` を元にした短い反復 |
| 構成 | `form::dance`。イントロはフィルタオープン型を多めに (0.5) |
| 和声 | major 0.45 / dorian 0.3 / minor 0.25。進行は ii7–V7–Imaj7、i7–iv7、vi7–ii7–V7–Imaj7 |
| DJ | house・deep house と重なる |
| 検査 (`disco_shape`) | スウィング 54〜58 %。マスターの LP のオートメーションがイントロかブレイクにある。ベースの 8 分のオクターブの割合 ≥ 0.5。リバーブのトラック数 ≤ 4 |
| 作業の分割 | (a)・(b)・(c)。R1 の後 |

### 4.7 psytrance

| 項目 | 計画 |
|---|---|
| テンポ | 136〜146 (中央 141)。136〜140 は progressive psy (裏打ちベース)、141〜146 は full-on (KBBB) |
| ドラム | キット `psy` (8 分以内の短いキック + クリック)、2・4 拍のクラップ、オープンハットはドロップでキックの間の 8 分、ヴァースはクローズ、16 分のハット、16 小節ごとのクラッシュ |
| ベース | `psy_bass` で KBBB (`bass_roll` の 1 発目を弱くした `bass_psy`)、progressive は `bass_off` |
| コード | ほぼ無し。パッドは薄く (`dark` 系と別の新プリセット、またはパッド無し)。ブレイクダウンだけパッド + 鍵盤 |
| リード | `psy_acid` と `psy_fm` のシーケンス (16 分、同じ音高の反復 + 強弱)。新しい `Style` PSY (音数 6〜12、音域 −2〜4、p_repeat 0.5、Pedal 0.4 / Repeat 0.4) |
| 構成 | `form::dance`。イントロ 16 多め、ブレイク 16 / 32、ドロップ 16 / 32 (32 のときは主題を 2 回) |
| 和声 | phrygian 0.45 / minor 0.45 / major 0.1 (Goa の明るい曲)。進行は i のペダル 8 小節 → bII → i、i–VII–VI–VII。転調しない |
| DJ | trance・chiptune と重なる |
| 検査 (`psy_shape`) | ドロップのベースの 16 分の 3 連打の割合 ≥ 0.7 (full-on)。キックの −20 dB までの長さ ≤ 8 分。コードの種類 ≤ 3 / 16 小節。フリジアンの曲 ≥ 3 割 |
| 作業の分割 | (a)・(b)・(c)。フリジアン・ドミナントは見送り (任意の追加) |

---

## 5. 合成エンジン・作曲側に足すと複数のジャンルで効く機能 (優先度順)

| 順 | 機能 | 効くジャンル | 規模 | 中身 |
|---|---|---|---|---|
| 1 | スウィングの一般化 (R1) | deep house, nu-disco, UKG, lo-fi, city pop, dubstep | 小 (作曲側) | `groove` のジャンルの判定を表にし、量とトラックを指定 (UKG は 64〜68 %、キック・スネアにも)。記法の拍数で書くので、エンジンは変えない |
| 2 | ビートの系統 (4 つ打ちでないドラム) | DnB, lo-fi, city pop, UKG, dubstep, future bass | 中 (作曲側) | 下の 1〜3 を行う。テスト `intro_outro_kinds` の「全拍にキック」を、系統ごとに「全小節の頭にキック・2 / 4 拍か 3 拍にバックビート」に変える |
| 3 | `gate` エフェクト (R2) | synthwave, city pop, (trance の音のゲート) | 小 | `threshold` / `hold` / `release`、`source` (ノート頭で開く)。ゲートリバーブ |
| 4 | `drive` の波形 (`shape: tanh / hard / fold / asym`) | hardstyle, gabber, happy hardcore, techno, UKG | 小 | 今の tanh に場合分けを足す。音量の正規化は今と同じ |
| 5 | リバーブ・ディレイの `dry` (既定 1) | techno (ランブル), ambient, dub techno | 小 | ドライを消して wet だけにする |
| 6 | レコードのノイズ (`DrumKind::Crackle` か fx の `vinyl`) | lo-fi, nu-disco, city pop | 小 | ノイズの床 + まばらなインパルス (シード由来で決定的)。テープの揺れは chorus の mix 1 で代用できるので、要るのはノイズだけ |
| 7 | フォルマントフィルタ (`filter.mode: vowel` + `vowel` 0〜1 で a→e→i→o→u を補間、BP 2〜3 本の並列) | UKG, future bass, nu-disco (トークボックス), happy hardcore (声の代用), dubstep (ヨイ) | 中 | ボイスごとの SVF を 2〜3 本並べ、`mods` の宛先に `vowel` を足す。描画の負荷は BP 3 本分 |
| 8 | 和音のピッチベンド (ノートの `bend` 記法か、`follow: chord` の変わり目でポリフォニックに滑らせる `glide_poly`) | future bass, synthwave (リードの句頭), tech house (ベース) | 中 | ボイスの割り当てを和音の声部で対応させ、音程を `glide` 秒で移す |
| 9 | FM のフィードバック (`fm_feedback`) / 3〜4 オペレータ | FM ゲーム音楽, city pop (DX7), synthwave (DX7) | 中 (フィードバックだけなら小) | モジュレータの自己帰還 1 本で「ギラッ」とした倍音が出る。4 オペレータとアルゴリズムは中〜大 |
| 10 | LFO のサンプル&ホールドとノートごとのリトリガ | dubstep, psytrance, techno | 小 | `LfoWave::Random`、`retrigger: true` |
| 11 | コードメモリー (形のまま半音で平行移動するボイシングの記法) | deep house, dub techno | 中 (記法と和声の数え方) | [sound_design.md](sound_design.md) の見送りの続き |
| 12 | 24 dB/oct のフィルタ (`slope: 24`) | acid (techno・psy), dubstep | 小〜中 | SVF の 2 段直列 |

ビートの系統 (5 章の 2) の中身:

1. `compose.rs` の `arrange` を「チップ / それ以外」から `Family` ごと (4 つ打ち / ビート / チップ) にする。新しい `beat_section` は `dance_section` と同じセクションの種類を受け、ドラムだけジャンルのパターンの組から置く。
2. ドラムのパターンの組を作る。キック・スネア・ゴースト・ハットの clip を 1 小節 × 4〜8 種、ジャンルごとに用意する。
   - DnB の 2 ステップ、ブーンバップ、ポップスの 16 ビート、2 ステップのガラージ、ハーフタイム、トラップのハットのロール。
3. 4 つ打ちを前提にした所をビートの系統で読み替える。
   - `ending::dance_setup` / `dance_intro` / `dance_outro`
   - `rhythm::accents` (キックのリズム変化をスネアのフィルに置き換える)
   - `form::vary` の `HalfTime`
   - キックのフェードイン

---

## 6. ジャンルの追加を楽にする整理 (小さなもの)

1. **ジャンルの一覧を 1 か所にする**:
   - `Genre` に `pub fn name(self) -> &'static str` と `pub fn label(self) -> &'static str` (表示名) を足す。
   - `ui.rs` の `GENRES` (表示名) と `FromStr` のエラーメッセージと `main.rs` のヘルプをそこから作る。
   - `ui.rs` の `[bool; 5]` は `[bool; compose::GENRES.len()]` にし、`dj.rs` のテストの `[f64; 5]` も同様にする。
   - 1 件ごとに 6 箇所を手で直す手間と、直し忘れが無くなる。
2. **ジャンルの系統 `Family`**:
   - `pub(crate) fn family(g) -> Family { FourOnFloor, Euro, Chip, Beat }` を作る。
   - `g == Genre::Chiptune` や `matches!(g, House | Trance | Edm)` (`dance`) の判定をこれに置き換える (`== / !=` 63 箇所のうち、系統の判定の分)。
   - 新しいジャンルが「その他」に落ちるのではなく、系統を 1 回選べば済むようになる。
   - ユーロビートの文法 (A / B / サビ) を synthwave・city pop で使うときも、`Family::Euro` で引ける。
3. **ジャンル固有の回帰テストの形をそろえる**:
   - `<genre>_shape` という名前にし、`genre_sound_report` の計測を使って、テンポ・ドラムの型・音源の分布・スウィングを見る。
   - 既存の `pianohouse_sound` / `eurobeat_shape` は名前を変えない。新しいものだけこの形にする。

大きな作り直し (ジャンルごとの設定を 1 つの構造体に集める) は提案しない。
表の多くは乱数の引き方 (シードの互換) と結び付いていて、まとめ直すと既存の 5 ジャンルの出力が変わる。

---

## 7. ユーザーに決めてもらう点

1. **deep house (と progressive house) を別のジャンルにするか、house (EDM) の中の種類にするか**
   - 選択肢:
     - (a) 別のジャンルとして UI に出す
     - (b) house の中で曲ごとに deep / tech / classic を選ぶ (UI は増えない)
   - **推奨: (a) deep house は別にする**。スウィング・コード・ベースの差が十分にあり、配信 BGM として選びたい場面がある。
   - progressive house は EDM と聞き分けにくいので足さない (EDM の中で progressive 寄りの割合を上げる程度)。
2. **最初に足すジャンルの数と順番**
   - 選択肢:
     - (a) 推奨の 5 つ (techno → deep house → synthwave → nu-disco → psytrance) を順に
     - (b) 配信向きを優先して techno → deep house → synthwave の 3 つで一度止めて聴く
   - **推奨: (b)**。3 つで追加の手順と音を確かめてから続ける。
3. **拍を重ねる相手がいないジャンル** (DnB・lo-fi・synthwave の大半・ambient) **の繋ぎ**
   - 今の動作:
     - DJ は繋ぎの区分を先に決めてから (重ねる 5 割) ジャンルを選ぶ (`Dj::next_link` → `next_genre`)。
     - 前の曲が孤立したジャンルで「重ねる」になると、近いジャンルが同じジャンルしか無いので必ず同じジャンルが続く (平均 2 曲)。
   - 選択肢:
     - (a) このままにする (同じジャンルが 2 曲ほど続くのは許す)
     - (b) 前の曲のジャンルに重ねられる相手がいなければ、重ねない区分にする (`next_link` にジャンルを渡す。小)
     - (c) `next_genre` で倍 / 半テンポも近いとみなす (lo-fi 85 ↔ DnB 170)
   - **推奨: (b)**。(c) は拍は合うがドラムの形が違いすぎる。
4. **疲れやすいジャンル** (hardstyle・gabber・happy hardcore・psytrance の full-on・dubstep の brostep) **を作るか、作るなら既定で有効にするか**
   - 選択肢:
     - (a) 作らない
     - (b) 作って UI では既定で無効
     - (c) 作って既定で有効
   - **推奨: 今回は (a)**。psytrance は progressive 寄りにして既定で有効。後で作るなら (b)。
5. **4 つ打ちでないジャンル (第 2 段階) で、setup の「全拍にキック」を緩めてよいか**
   - 新しい規則は「全小節の頭にキック、バックビートは 2・4 拍 (ハーフタイムは 3 拍)」。
   - **推奨: 緩める**。DnB・lo-fi・UKG を 4 つ打ちの setup にすると、曲の入りでジャンルが分からない。
6. **ambient の扱い**
   - 選択肢:
     - (a) 拍の無い ambient を作る (ドロップ・setup・重ねる繋ぎの仕様の例外を多く作る)
     - (b) 薄いビートのある chillout / ambient house (90〜110 BPM) にして、仕様は他と同じにする
     - (c) 作らない
   - **推奨: (b)** を第 2 段階で。
7. **声ネタの代用 (フォルマントの「オー / アー」) を作るか** (UKG・future bass・nu-disco で効く、中規模)
   - **推奨: 第 2 段階で UKG / future bass を足すときに作る**。それまではリード・パッドで代用する。
8. **明るさの設定と、暗いのが定番のジャンル** (techno・psytrance) の関係
   - 「とても明るい」を選んだとき、techno / psytrance を長調 (major / lydian) で作るか、候補から外すか。
   - **推奨: 外さず、ジャンルで成り立つスケールだけ残す** (今の `mood_scales` の `ok` と同じ方式)。techno は major と mixolydian まで、psy は major まで。
9. **UI の並び**: ジャンルのトグルが 10 個以上になる。並べ方を決める。
   - **推奨: テンポ順** (近いもの同士が重ねて繋がる関係が見える)。

---

## 8. 決定済みの仕様との整合 (候補ごとのぶつかる点と対処)

| 仕様 | ぶつかる候補 | 対処の案 |
|---|---|---|
| セクションは 8 / 16 / 32 小節、開始は 8 の倍数 + 1 | 無し (どのジャンルも 8 小節単位が定番)。synthwave の post-chorus 4 小節だけ合わない | post-chorus は 8 にするかリフ (8) にまとめる |
| 先頭は setup 8 小節 (打楽器 + 簡素なベース) | lo-fi (82 BPM で 23 秒)、ambient (打楽器が無い)、DnB・UKG・dubstep・lo-fi・city pop (4 つ打ちでない) | 遅いジャンルは 23 秒を許す (lo-fi のイントロとして普通)。ビートの系統の setup は「そのジャンルのドラム + 主音のサブ」。ambient は 6 の (b) |
| 曲の長さ 2:00〜5:00 | lo-fi は本来 1〜3 分 | 2:00〜3:00 に寄せる (構成の引き直しの目標を 2:30 に。`form::generate` の `180.0` をジャンルで変える) |
| 描画は曲の長さの 1/15 以内 (今は 22〜32 倍) | future bass (16 ボイス × 2 × 和音)、ambient (長いリバーブ・パッド多数)、hardstyle (歪みの多段) | ユニゾンは 7〜9 まで。パッドは 2 本まで。`track_cost` で確かめる |
| メロディはスケール内 (コードトーン + 経過音、dim / sus のときだけその構成音) | psytrance・dubstep の無調・三全音のリフ、city pop の丸サ進行の III7 (♯5 度の音)、techno の無調のリフ | リフはスケール内のペダルと同音連打で「らしさ」を出す (無調にしない)。III7 は今の `tidy` (コードがスケール外の音を含むときは臨時記号を合わせる) の範囲 |
| 弱起はセクション頭のみ | 無し | |
| 最後のドロップが最も厚い | ambient (ドロップが無い)、lo-fi (ループの反復) | lo-fi は最後の主題に対旋律と pad2 を足す。ambient は最後の「満ちる」区間を Drop 扱いにする |
| dim / sus はスパイス | city pop (dim・sus4 が定番) | 予算 (`sus_budget` / `dim_budget`) を少しだけ増やす (dim のある曲 2 割以下の範囲で) |
| 明るさ 5 段階 (モード) | techno・psy (暗い前提)、city pop・nu-disco (明るい前提) | 7 の質問 8 |
| 転調はセクションの頭 | 無し (新しいジャンルは転調を少なく) | |
| テンポ差 8 % 超は重ねない | 孤立するジャンル (DnB・lo-fi・ambient・synthwave の大半) | 7 の質問 3 |
| モノラル互換 | future bass (広い supersaw)、synthwave (コーラス)、lo-fi (テープの揺れを chorus で) | `haas` を使わない (既存の方針)。`stereo_width_and_mono` の範囲を守る |
| RMS −17〜−14 dBFS | lo-fi・ambient (静かな美学)、hardstyle・gabber (詰め込んだ音圧) | どれも範囲に合わせる (`master_volume` をジャンルで)。lo-fi は −16〜−17 寄り、ハード系は −14 寄りで頭打ち |

---

## 9. 出典の一覧

本文で URL を付けたものが全部。主なものは次のとおり:

- EDMProd: techno, progressive house, classic deep house, synthwave, future bass, liquid DnB, dubstep, lofi hip hop, hardstyle
- Native Instruments: progressive house, deep house, tech house, french house, hardstyle, lo-fi hip hop
- Attack Magazine: synthwave drums, UK garage, 2-step
- MusicRadar: tech house groove, french house, 80s synth track, happy hardcore tips, rave piano, DnB grooves, liquid DnB chords, UK garage, ambient tips, Sega synth
- Sound On Sound: dubstep basics
- Splice: filter house, lofi, ambient
- Beatportal: peak-time techno, melodic techno
- Bonedo: psytrance (2 本)
- Loopmasters: future bass drop
- UJAM: nu-disco
- Babyaudio・Gearnews・nippon.com・flat.io: city pop
- RBMA: J-core
- Wikipedia: Synthwave, Happy hardcore, Future bass, Drum and bass, 2-step garage, Dubstep, French house, Psychedelic trance, Hardstyle, Gabber, Mainstream hardcore, Chill-out music, J-core, Yamaha YM2612, City pop, Royal road progression

一次資料が見つからず「推定」にした主な点:

- city pop のテンポ・スラップベースの作り
- gabber の構成
- deep house のスウィングの割合
- lo-fi のスウィングの割合
- 各ジャンルの配信 BGM としての向き不向き (全部推定)
