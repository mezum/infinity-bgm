# Breakbeat Hardcore (`breakbeat-hardcore`) の作曲ルール

- 実装: `crates/genres/breakbeat-hardcore/src/breakbeat_hardcore.rs` (`seed_salt`: 34、`Genre::BreakbeatHardcore`、系統 `Group::Hardcore`)。
  別名なし
- テストと基準: `crates/compose/src/compose/tests/genre/breakbeat_hardcore.rs`、曲全体を描画するテストは `tests/render/genre/breakbeat_hardcore.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/breakbeat-hardcore.txt`
- 仕様: ユーザーの仕様 (2026-12-16) を正とする。要点は docs/genres/happy-hardcore.md 12.1 の後の節 (原文は公開のリポジトリには載せていない)。ユーザーの決定: ハッピーハードコアを年代で 3 つに
  (90 年代前半 = このジャンル、90 年代後半 = `happy-hardcore`、2000 年代 = `uk-hardcore`)

## 0. 位置づけと 3 つの分け方

| | breakbeat-hardcore (90 年代前半) | happy-hardcore (90 年代後半) | uk-hardcore (2000 年代) |
|---|---|---|---|
| ブレイクビーツ | 全曲。ヴァースはキックをブレイクビーツに替える、サビは 4 つ打ち + ブレイクの層、サビの前の区切りはチョップのフィル | 曲の 3 割だけ。ヴァースに層、サビの前にフィル。サビは 4 つ打ちだけ | 無し |
| リード | レイヴ・スタブ (シンセブラス・オルガン) / フーバー。スーパーソーは使わない | saw / 矩形 / フーバー + スーパーソーのスタブ、イントロ・ブレイク・フィルにオルガンのスタブのアクセント | スーパーソー |
| ピアノ | 仕様 2・3 のリフ (happy-hardcore と同じ部品) | 仕様 2・3 のリフ | (触らない) |
| BPM | 155〜165 | 166〜176 | 168〜176 |

ほかの部分 (構成・主旋律・進行・キット・ブレイク・パッドなど) は happy-hardcore の定義をそのまま借りる (`..hh::DEF`)。

## 1. テンポ・拍子・キー

- BPM 155〜165 (中央 160)。出典: 1992 年初め〜1993 年中ごろに 135 → 155 BPM、1993 年のハッピーハードコアは「160bpm」[B2]。
  依頼の仮の値 (150〜170) を出典で狭めた。1992 年の 140〜155 [B3] は含めない (1993〜95 年の型にするため)。
- 重ねる繋ぎ (±3 BPM) の相手は happy-hardcore の下端 (166) と jcore (164〜174)。
- スケール: 長調 0.55・ミクソリディア 0.1・短調 0.35 (長調系 6.5 割) — **推定** (祝祭的な曲が主だが、1992〜93 年にダークコアへ分かれる前の
  短調も残す。出典に割合は無い)。基準 `LIMITS.minor_max` 0.45。
- 転調: happy-hardcore と同じ (最後のサビの前で半音 / 全音上げる、曲の 4 割)。

## 2. 曲構成

happy-hardcore と同じ歌もの型 (ヴァース → サビ、ピアノのブレイク → スネアロール → サビ)。仕様 1 のとおりイントロ〜ヴァースはブレイクビーツ、
ドラムで開けた感じを出すためにサビで四つ打ちへ替える (4 章)。イントロ・アウトロのキックは毎拍の 4 つ打ちのまま (DJ のミックス、共通の検査
`intro_outro_kinds`)。初期の曲の構成の出典は見つけていない (未確認)。

## 3. コード進行

happy-hardcore と同じ (問いと答えの 4 小節の組。答えは最後の小節だけ変える = ターンアラウンド。仕様 2)。

## 4. ドラム

- キット hardcore (happy-hardcore と同じ)。
- `Hooks::rework` (`breakbeat_hardcore::rework`):
  1. ヴァースとサビの 4 つ打ちの小節に、ブレイクのスネアの層 `brk` (happy-hardcore の型 `hh_brk_amen`・`hh_brk_two`・`hh_brk_roll` から曲ごとに 1 つ) を重ねる。
  2. サビの直前の区切りの小節 (サビでないセクションの最後の小節) は 1 小節のチョップのフィル `hh_brk_chop` (アーメン風の 2 拍 + 16 分で詰めるスネア)。
  3. ヴァースの 4 つ打ちのキックを、ブレイクビーツのキックの型 (`bh_brk_kick` = アーメン風、`bh_brk_kick2` = 2 ステップ。jcore と同じ形) に替える。
  4. レイヴのスタブのアクセント (happy-hardcore と同じ `rave_accents`)。
- jcore との違い: jcore はブレイクビーツの区間でキックを替え、サビは「キックを替えたブレイク」か「4 つ打ちだけ」。このジャンルの
  サビは「4 つ打ちのキック + ブレイクの層」(指標「サビが 4 つ打ち + 層」: このジャンル 0.95、jcore 0.00。9 章)。

## 5. ベースライン

- サイン波のサブ (happy-hardcore のベースのトラックの波形をサインに、1 オクターブ下の重ねは無し、音量 0.35)。出典: 「the classic sound of
  rave bass is the Akai sine test tone」[B1]、「deep sub-bass」「the breakbeats and sub-bass」[B2]、「Sub-bass was intensified」[B3]。
- 刻み (8 分裏・16 分の裏) は happy-hardcore のまま — **推定** (初期のサブベースの刻みの出典は無い)。リース (Reese) は jungle の音で、
  出典 [B3] [B2] はハードコアのベースとして挙げていないので使わない。

## 6. メロディ / リード

- 主旋律の作り方は happy-hardcore と同じ (`HAPPY`)。
- リードの音色: シンセブラス 0.35・オルガン (`house_organ`) 0.3・フーバー (`hard_hoover`、歪み + コーラス) 0.35。仕様 4 では 90 年代前半〜中期の
  古いレイヴらしさはレイヴ・スタブ (短く打つ和音。シンセブラスやオルガンの音色) で出す。フーバーは 1991 年の Mentasm からのハードコアの
  音 [B2] [B3] なので候補に入れた (仕様に無い点。**仮**)。
- サビの 8 分裏のスタブ (`stab`): オルガン / シンセブラス / ハウスのスタブ (`house_stab`) を等確率 (happy-hardcore のスーパーソーの代わり)。

## 7. 音色・編成

happy-hardcore のトラック (`hh::tracks`) を作り、次を差し替える (`breakbeat_hardcore::tracks`):

| トラック | 差し替え |
|---|---|
| bass | サイン波のサブ、音量 0.35 |
| stab | レイヴ・スタブ (オルガン / シンセブラス / ハウスのスタブ) |
| lead | シンセブラス / オルガン / フーバー |
| keys・lead2・vox | エンベロープ・フィルタを少し変える (共通の検査 `melody_parts_per_genre` は「同じ音源を共有するジャンルの組が 0」) |

ピアノのリフ (chords) は happy-hardcore と同じ部品 `PIANO_RIFFS` (仕様 2・3。happy-hardcore.md 12 章)。

## 8. 単調さ回避

曲ごとに変わるもの: リード (3 種)、サビのスタブ (3 種)、ブレイクの層の型 (3 種)、ヴァースのキックの型 (2 種)、ピアノのリフの型 (3 種)、
アルペジオ・鍵盤・パッドの音色、構成。

## 9. 検証と実測

作業中の検査: 作曲だけ `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render`、
描画は `IBGM_GENRES=breakbeat-hardcore ... tests::render`。

ジャンル専用のテスト (`tests/genre/breakbeat_hardcore.rs`): `breakbeat_hardcore_shape` (形)、`hardcore_eras_apart` (3 つのハードコアと
jcore を同じ指標で数え、分かれていることを確かめる。値は happy-hardcore.md 12.4 の表)。
描画 (`tests/render/genre/breakbeat_hardcore.rs`): `breakbeat_hardcore_loudness` (seed 1〜12、RMS -17〜-14、peak -1.3 以上、モノラル化 -1.5 以内)。

### 9.1 実測 (2026-12-16、コンテナで描画)

| 項目 | breakbeat-hardcore | happy-hardcore (参考) |
|---|---|---|
| RMS (seed 1〜12) | -15.19〜-14.79 dB (ばらつき 0.40 dB) | -15.81〜-14.66 dB (ばらつき 1.14 dB) |
| peak | -1.00 dBFS (全 seed) | -1.00 dBFS (全 seed) |
| モノラル化 | -0.72〜-0.34 dB | -0.74〜-0.41 dB |
| NaN | 0 | 0 |

`stereo_width_and_mono` (S/M -10.5 dB 以上) も 2 ジャンルとも通った。

## 10. 出典

- [B1] MusicRadar: How to make a '90s hardcore rave track like Calvin Harris's Hypnagogic https://musicradar.com/how-to/how-to-a-make-a-90s-hardcore-rave-track-like-calvin-harriss-hypnagogic-i-cant-wait
  (サインのサブ「Akai sine test tone」、M1 のピアノ。曲は 140 BPM の 1992 年風)
- [B2] Toucan Music: History of UK hardcore rave music https://toucanmusic.com/articles/ukhardcore/ (テンポの年ごとの推移、サブベース、
  フーバー (Mentasm)、スタブ = オーケストラヒットかシンセの和音の 1 発)
- [B3] Wikipedia: Breakbeat hardcore https://en.wikipedia.org/wiki/Breakbeat_hardcore (4 つ打ち + ヒップホップのブレイクビーツ、サブベース、
  フーバー、ハウスのピアノのリフ。1992 年末にダークコア・ジャングル・ハッピーハードコアに分かれる。年代のテンポの数字は無い)
- happy-hardcore.md 11.6 の [H2] [H5] [H6] (1993 年の「a bouncy 4/4 kick running alongside the breakbeat」ほか)

## 11. ユーザーへの質問の案

1. BPM は 155〜165 でよいか (出典は 1993 年 160。もっと遅い 1992 年寄り (140〜155) にするか)
2. 短調の曲を 3.5 割入れてよいか (ダークコア寄りの暗い曲も混ぜる / 長調だけにする)
3. ヴァースのキックをブレイクビーツに替える (4 つ打ちを抜く) のでよいか (4 つ打ち + ブレイクの層のままにする案もある)
4. フーバーをリードの候補に入れてよいか (仕様のレイヴ・スタブだけにする案もある)
5. 声ネタ (早回しの高い声) は作らない決定のままでよいか (90 年代前半の大きな決め手)
6. ベースはサイン波のサブでよいか (リース・ベースは入れない)
