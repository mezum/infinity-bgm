# 音作りの早見表 (作曲担当向け)

音色プリセットとエフェクトチェーンの組み合わせ例。プロパティの意味と既定値は README の「音源」「エフェクトチェーン」を参照。数値は出発点で、曲ごとに調整する。チェーンは **上から順に信号が流れる**。

全体の方針:

- 低域を持つのはキック・ベースだけにして、それ以外は `eq` の `hp` で 100〜300 Hz 以下を切る (濁り防止。負荷もほぼ無い)
- キックとぶつかるパート (ベース・パッド・コード・リード) にはサイドチェインを掛ける。拍で形を決めたいなら `duck`、自然に追従させたいなら `comp` の `source: kick`
- 空間系 (`delay` → `reverb`) はチェーンの最後。リバーブには `lowcut` (200〜400 Hz) を入れて低域を濁らせない
- リバーブはトラックごとに負荷が掛かるので、1 曲で 4〜5 本までを目安にする
- `haas` はモノで打ち消すので、キック・ベース・主役のリードには使わない

## リード

| 用途 | 音源 | チェーン |
|---|---|---|
| supersaw リード (trance / EDM) | `preset: supersaw` | `eq` (hp 200, mid2 +2 @ 3 kHz) → `chorus` (rate 0.6, mix 0.3) → `comp` (source kick, threshold -26, ratio 4) → `delay` (0.75 拍, fb 0.35, mix 0.2, lowcut 400) → `reverb` (size 0.8, mix 0.2, predelay 20, lowcut 250) |
| ユーロビートのリード | `preset: supersaw`, `unison: 5`, `filter: { cutoff: 7000 }` | `eq` (hp 250) → `delay` (0.75 拍, pingpong) → `reverb` (size 0.6, mix 0.15) |
| チップのリード | `preset: chip_lead` (ディレイビブラート入り) | `crush` (bits 7, mix 0.4) → `delay` (0.5 拍, fb 0.25, mix 0.2, pingpong: false) |
| チップのピッチスライド | `preset: chip_square` + `env2: { decay: 0.05 }` + `mods: [{ src: env2, dst: pitch, depth: 5 }]` | (なし) |
| FM ベル | `preset: fm_bell` | `eq` (hp 300) → `delay` (0.75 拍) → `reverb` (size 0.85, mix 0.3, predelay 30) |

## ベース

| 用途 | 音源 | チェーン |
|---|---|---|
| ハウス / トランスの裏打ちベース | `osc: saw, voices: 1, sub: 0.5` + filter lp (cutoff 400, env 2.5) | `drive` (amount 2, mix 0.3) → `eq` (hp 35, mid -3 @ 300 Hz) → `comp` (source kick, threshold -30, ratio 8, attack 1, release 120) |
| サブベース | `preset: sub_bass` | `eq` (hp 30) → `comp` (source kick, threshold -32, ratio 8, release 150) |
| reese | `preset: reese` | `drive` (amount 3, mix 0.5) → `eq` (hp 35, lp 4000) → `phaser` (sync 8, depth 1, mix 0.3) → `comp` (source kick) |
| acid (303) | `preset: acid`。アクセントは `@120` など強いベロシティ、スライドはタイ `~` | `drive` (amount 3, mix 0.6) → `eq` (hp 80) → `delay` (0.75 拍, fb 0.45, mix 0.2, lowcut 300) |
| FM ベース | `preset: fm_bass` | `eq` (hp 35) → `comp` (source kick) |

## コード・パッド・アルペジオ

| 用途 | 音源 | チェーン |
|---|---|---|
| パッド | `preset: pad` | `eq` (low -4 @ 250 Hz, hp 120) → `chorus` (sync 8, depth 4, mix 0.4, phase 0.5) → `comp` (source kick, threshold -30, ratio 6, release 200) → `reverb` (size 0.9, mix 0.3, predelay 30, lowcut 200, highcut 7000) → `width` (1.3) |
| ハウスのスタブ | `preset: stab` | `eq` (hp 200) → `flanger` (sync 8, feedback 0.6, mix 0.3) → `comp` (source kick) → `reverb` (size 0.5, mix 0.2) |
| プラック / アルペジオ | `preset: pluck` | `eq` (hp 250) → `delay` (0.75 拍, fb 0.4, mix 0.25, lowcut 400) → `duck` (depth 0.5) |
| エレピ / オルガン | `preset: fm_epiano` / `preset: organ` | `eq` (hp 150) → `tremolo` (sync 0.5, depth 0.3, phase 0.5) → `reverb` (size 0.6, mix 0.2) |
| 撥弦 (ギター / ハープ風) | `preset: ks_pluck` | `eq` (hp 150) → `haas` (time 12, mix 0.7) → `delay` (0.5 拍, mix 0.2) |

## ドラム

| 用途 | 音源 | チェーン |
|---|---|---|
| キック | `kind: kick` | `eq` (low +2, mid -3 @ 350 Hz, hp 30)。サイドチェインの検出元になる |
| スネア / クラップ | `kind: snare` / `clap` | `eq` (hp 150) → `reverb` (size 0.4, damp 0.6, mix 0.2, predelay 15, lowcut 300) |
| ハット | `kind: hat`, `attack: 0.001` | `eq` (hp 400) → `notepan` (alternate, depth 0.3) または `autopan` → `comp` (source kick, threshold -30, ratio 3) で軽く揺らす |
| ライド / パーカッション | `kind: ride` | `eq` (hp 500) → `notepan` (random, depth 0.5) |
| ライザー | `kind: riser` | `eq` (hp 300) → `delay` (0.5 拍, fb 0.3) → `reverb` (size 0.8, mix 0.3) |

## マスター

`eq` (low +1, high +1, hp 25) → `comp` (threshold -12, ratio 2, attack 10, release 200, knee 6) → (必須のリミッタ)。DJ 風の遷移には `filter` を最後に置いて `fx.filter.cutoff` をオートメーションする。

## リバーブの使い分け (種類の代わりにパラメータで)

| 雰囲気 | size | damp | predelay | lowcut / highcut |
|---|---|---|---|---|
| ルーム (スネアの響き) | 0.3〜0.5 | 0.5〜0.7 | 5〜15 ms | 300 / 8000 |
| ホール (パッド・リード) | 0.8〜0.95 | 0.3〜0.5 | 20〜40 ms | 200 / 7000 |
| プレート風 (ボーカル的なリード) | 0.6〜0.75 | 0.1〜0.2 (明るく) | 0〜10 ms | 300 / 0 |

## ジャンル別の傾向

- **trance**: supersaw リード + パッドに長いリバーブ、全パートにサイドチェイン (comp でも duck でも)。アルペジオにピンポンディレイ
- **house**: スタブ + 裏打ちベース。フランジャーやフェイザーを薄く、ハットに notepan。リバーブは短め
- **EDM**: reese / FM ベースに drive、ドロップのリードは supersaw + 強めのサイドチェイン (ratio 8〜10)
- **eurobeat**: supersaw / ブラス系リードにディレイ、ベースは 8 分のオクターブ。リバーブは控えめ
- **chiptune**: `chip_square` / `chip_lead` + `crush`、ドラムは `noise: lfsr`。リバーブは使わず、短いディレイと notepan / autopan で広げる。ビブラートは `lfo1` + `delay` (ディレイビブラート)、ピッチスライドは `env2` → pitch
