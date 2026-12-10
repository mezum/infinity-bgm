# examples/ の選定と検証

`examples/` の生成例 (`gen_*.yaml`)・2 曲組 (`pair_a` / `pair_b`)・手書きの手本 (`neon_highway` / `sunset_drive`) をどう選び、どの数値で確かめたかの記録。耳では聴いていないので、「良い」の根拠は全て下の指標。

**現在の生成例は暫定**。作曲アルゴリズム (dim / sus の置き場所、展開前のキメ、構成の種類) を変えたら、下の手順で選び直す。

## 選び直す手順

```sh
cargo build --release
# 1. 各ジャンル N シードを作曲・描画して、点数の高い順に表にする (5 ジャンル並列。32 シードで数分)
EX_SEEDS=32 cargo test --release -- --ignored examples_report --nocapture > report.md
# 2. 表を見て、ジャンルごとに 1 曲選ぶ (下の「基準」)。決めたら書き出す
./target/release/infinity-bgm generate --genre house --seed 25 -o examples/gen_house.yaml   # 他のジャンルも同様
# 3. 2 曲組: pair_a を決め、--after で pair_b の候補を数シード作って同じ表で比べる
./target/release/infinity-bgm generate --genre house --seed 24 -o examples/pair_a.yaml
for n in 1 2 3 4 5 6 7 8; do
  ./target/release/infinity-bgm generate --genre trance --seed $n --after examples/pair_a.yaml -o /tmp/pb_$n.yaml
done
EX_FILES=/tmp/pb_1.yaml,/tmp/pb_2.yaml,... cargo test --release -- --ignored examples_report --nocapture
./target/release/infinity-bgm generate --genre trance --seed 5 --after examples/pair_a.yaml -o examples/pair_b.yaml
# 4. 検証 (下の「検証」)
./target/release/infinity-bgm mix examples/pair_a.yaml examples/pair_b.yaml --transition all --excerpt 8 -o /tmp/pair.wav
```

`EX_FILES=a.yaml,b.yaml` を付けると、作曲せずにその譜面 (手書き含む) を同じ指標で出す。実装は `src/compose/tests.rs` の `examples_report`。

## 指標と点数

表の列 (どれも最終的な譜面から計算する。`src/compose/stats.rs`):

| 列 | 中身 |
|---|---|
| sus・dim / 借用 | sus2・sus4・7sus4・dim・dim7・m7b5 の和音の数 (`color_places` の合計) / 臨時記号付きの度数のコード (借用和音・セカンダリードミナント・転調の準備) の数。どちらも 8 小節あたり |
| 転調 / 予兆 | 転調するセクションの名前に書かれた上げ幅・手法・予兆 / `foreshadow_lead` (予兆が転調の何小節前から始まるか) |
| アウトロ | アウトロの型 (セクション名) |
| ドロップのベース | ドロップでいちばん長く鳴るベースのパターン (アプローチノート版 `_f` はまとめる。チップチューンは三角波のトラック) |
| 同音 / 2 度 / 6 度以上 | メロディの隣り合う音程の割合 (`analyze`) |
| 跳躍後の反行 | 5 度以上の跳躍の次が反対向きの割合 |
| 非和声音 / 浮いた音 | `nct`: コードトーン以外の割合 / 経過音・刺繍音などで説明できない音の割合 |
| 半音衝突 | `clashes`: 同時に鳴る持続音の半音の衝突の割合 |
| 最後のドロップが最高音 | `climax`: 最後のドロップのメロディの最高音が曲全体の最高音以上か |
| RMS / peak / NaN | 描画した PCM (dBFS) |

点数 (高いほど良い。表はこの順に並ぶ):

```
  2   × 最後のドロップが最高音
+ 0.5 × 長調系 (major / mixolydian / lydian / pentatonic_major)
− 0.5 × (sus・dim + 借用) の 8 小節あたりの数
+ 1   × 転調あり  + 1 × 予兆が 2 小節以上前から
+ (跳躍後の反行 − 0.5)
− 10 × 半音衝突 − 20 × 浮いた音
− 3 × |2 度 − 0.41| − 2 × |同音 − 0.18| − 5 × max(0, 6 度以上 − 0.15)
− 5 (RMS が -17〜-14 dBFS の外)
```

2 度・同音の目標値は README の「検証」にあるジャンル平均の目安の中央。点数は候補を絞るためのもので、最後は人が表を見て決める。

## 基準

1. 点数の上位から (各ジャンルの上位 5〜7 曲)
2. **素直な進行**: sus・dim / 借用が少ない (目安 8 小節あたり合わせて 1 未満)
3. **暗すぎない**: 長調か、短調なら借用の少ない明るい進行 (トランス・ユーロビートは短調が基本なので短調も可)
4. 最後のドロップが最高音、転調と 2 小節以上前からの予兆、RMS -17〜-14 dBFS、浮いた音 1% 未満、半音衝突 0 に近い
5. 5 曲でキー・テンポ・転調の手法・アウトロの型・ドロップのベースがなるべく被らない
6. ジャンルらしいベース (ハウス = トレシーロ / シンコペ / ポンプ、トランス = ローリング / オフビート、EDM = エレクトロ / 付点 8 分、ユーロビート = オクターブ / ギャロップ、チップチューン = 三角波)

## 結果 (暫定、2026-12-10 の作曲アルゴリズム、各ジャンル 32 シード)

| ファイル | seed | 点 | キー | sus・dim / 借用 | BPM | 小節 (長さ) | 転調 (予兆) | アウトロ | ドロップのベース | 同音 / 2 度 / 6 度以上 | 非和声音 / 浮いた音 | 半音衝突 | 最高音 | RMS |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| gen_house | 25 | 4.37 (2 位) | C major | 0.7 / 0.3 | 140 | 96 (2:44) | +2 ドロップ 9 小節目から、クロマチック (ii-V + ライザー、5 小節前) | motif + echo | tresillo | 0.20 / 0.44 / 0.00 | 0.15 / 0.000 | 0.000 | ○ | -14.6 |
| gen_trance | 14 | 4.08 (2 位) | F minor | 0.3 / 0.0 | 147 | 96 (2:36) | +1 sus4→V7 (上がる sus + ライザー、8 小節前) | half time | roll | 0.16 / 0.34 / 0.03 | 0.12 / 0.000 | 0.000 | ○ | -15.0 |
| gen_edm | 20 | 4.54 (1 位) | B major | 0.5 / 0.2 | 141 | 88 (2:29) | +1 ドロップ 9 小節目から、ドミナント (上がる sus + ヒント + ライザー、6 小節前) | strip | electro | 0.17 / 0.37 / 0.03 | 0.10 / 0.000 | 0.000 | ○ | -15.5 |
| gen_eurobeat | 12 | 4.02 (4 位) | G minor | 0.3 / 0.2 | 147 | 96 (2:36) | +2 トラックドライバー (ヒント + ライザー + キメ、6 小節前) | cadence kime | gallop | 0.15 / 0.35 / 0.04 | 0.15 / 0.000 | 0.000 | ○ | -15.7 |
| gen_chiptune | 9 | 4.57 (2 位) | A♭ mixolydian | 0.2 / 0.4 | 148 | 104 (2:48) | +2 ♭VI–♭VII (ii-V + ヒント、7 小節前) | strip | (三角波) | 0.18 / 0.37 / 0.02 | 0.15 / 0.000 | 0.000 | ○ | -16.1 |
| pair_a | house 24 | 4.52 | A major → B major | 0.4 / 0.2 | 141 | 80 (2:16) | +2 ピボット (上がる sus + ヒント + ライザー、8 小節前) | strip | tresillo | 0.25 / 0.43 / 0.00 | 0.14 / 0.000 | 0.000 | ○ | -15.8 |
| pair_b | trance 5 (`--after pair_a`) | 3.74 | A♭ minor (= B major の平行調) | 0.4 / 0.1 | 142 | 96 (2:42) | +1 ドロップ 9 小節目から、sus4→V7 (7 小節前) | beat only | gallop16 | 0.25 / 0.29 / 0.03 | 0.11 / 0.000 | 0.000 | ○ | -15.2 |

選んだ理由:

- 5 曲でキー (C / F / B / G / A♭)・転調の手法 (クロマチック / sus4→V7 / ドミナント / トラックドライバー / ♭VI–♭VII)・ドロップのベースが全部違う。アウトロは strip が 2 曲 (EDM とチップチューン) で、他は motif + echo / half time / cadence kime
- 各ジャンルの 1 位を採らなかったもの: ハウス 1 位の seed 24 は A major・strip で EDM・ユーロビート候補と被るので 2 曲組の A に回した。トランス 1 位の seed 28 は C minor でハウスの C major と主音が同じ。ユーロビート 1 位 / 2 位の seed 16 (A major、sus4→V7) / 10 (half time) はトランスと手法かアウトロが被る。チップチューン 1 位の seed 8 は G major・half time でユーロビート (G minor)・トランスと被る
- 長調はハウス・EDM・チップチューン (と 2 曲組の A)。トランスとユーロビートは短調だが、sus・dim / 借用が 8 小節あたり 0.3 / 0.0〜0.2 と少ないものを選んだ
- 2 曲組の B は、`--after` の 8 シードのうち転調がある 5 曲から、A の最後のキー (B major) の平行調で点数が最も高いもの。テンポ差 1 BPM

## 手書きの曲

同じ表 (`EX_FILES`) の数値:

| ファイル | 点 | キー | sus・dim / 借用 | BPM | 小節 (長さ) | 転調 (予兆) | アウトロ | ドロップのベース | 同音 / 2 度 / 6 度以上 | 跳躍後の反行 | 非和声音 / 浮いた音 | 半音衝突 | 最高音 | RMS / peak |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| neon_highway | 4.32 | F major → G major | 0.3 / 0.1 | 144 | 88 (2:27) | +2 sus4→V7 (ii–V + V のペダル + ライザー、4 小節前) | strip | roll | 0.07 / 0.47 / 0.01 | 1.00 | 0.17 / 0.005 | 0.000 | ○ | -16.3 / -2.2 |
| sunset_drive | 2.66 | B♭ major | 0.2 / 0.0 | 142 | 80 (2:15) | なし | motif + echo | tresillo | 0.07 / 0.41 / 0.00 | 1.00 | 0.14 / 0.000 | 0.000 | ○ | -16.1 / -1.0 |

- 和音の彩りは、neon_highway が 24 小節目の最後の 2 拍の経過和音 `1#(dim)` (I → ii を半音で繋ぐ) と、ドロップ直前の sus4 (32 小節目、64 小節目の転調の準備 `6(7sus4) 6(dom7)`) だけ。sunset_drive は dim なし、sus4 はドロップ直前の 2 小節 (32・56) の前半だけ
- sunset_drive の点数が低いのは転調が無い (−2) ため。同音が 0.07 と目安 (0.18) より少ないのは、リフを同音連打ではなく分散和音 + 経過音で作ったため
- neon_highway の浮いた音 0.005 (0.5%) は場所を特定していない (`NCT_DEBUG` は生成曲用)

## 検証 (この版)

- 全 examples (11 曲) を `render`: NaN/Inf 0。peak は手書き・機能見本が -2.2〜-1.0 dBFS、生成例はリミッタの上限 (-1.0 dBFS)。RMS は機能見本を除く 9 曲で -16.3〜-14.6 dBFS (fx_showcase -15.5、genre_sounds -16.7)
- sunset_drive のリミッタ前のピーク (マスター -6 dB で描画 + 6 dB) は -0.7 dBFS (リミッタは 0.3 dB 程度しか掛からない)。neon_highway は -2.2 dBFS で掛からない
- `mix pair_a pair_b --transition all --excerpt 8`: 全 7 種で NaN 0、peak 0.85〜0.97 (クリップなし)。拍ずれ: cut / echo / reverb / scratch / roll ≤ 0.05 ms、filter_sweep 0.21 ms、long_mix 0.29 ms (検出を直した後の値。下記)
- `mix neon_highway sunset_drive --transition all --excerpt 8`: 全 7 種で NaN 0、peak 0.68〜0.80

### 拍ずれの指標について (要調査)

`mix` の拍ずれ (`dj::verify_alignment`) は、重なる種類では「B の各キックと最寄りの A のキック」を比べ、1/4 拍未満なら数える。A のキックが拍の上にあることを前提にしているので、ミックス区間に付点 8 分のキメなど裏のキックがあると、ほぼ 1/4 拍 (144 BPM で 103 ms) のずれとして数えてしまう (neon_highway → sunset_drive の long_mix で 103 ms。neon_highway の 80 小節目のキメがミックス区間に入る)。作曲側で展開前のキックを 8 分・付点にすると、生成曲どうしでも同じことが起きる。

pair_a → pair_b の long_mix の 62 ms、gen_house → gen_edm の 55 ms は、実際の拍ずれではなく `dj::onsets` の誤検出だった (解決済み)。全体の最大に対する固定のしきい値だったので、フェード中の小さいキックや、余韻の長い big room のキックで、アタックではなく胴鳴りの波打ちを拾っていた。「この先 50 ms の山の 50 %」を越えた位置を取る形に直し、逆再生のキックを計測から外した。直した後は生成例のどの組でも long_mix の拍ずれは 1 ms 未満。
