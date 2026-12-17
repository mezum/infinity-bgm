# examples/ の選定と検証

> ジャンルの名前の付け直し (2026-12-14): edm → `bigroom` (Big Room)、house → `pianohouse` (Piano House)、techno → `peaktime` (Peak Time Techno)、trance → `uplifting` (Uplifting Trance)、dubstep → `melodicdubstep` (Melodic Dubstep)、hardstyle → `euphoric` (Euphoric Hardstyle)。旧名の別名は無い。日付つきの調査・記録の本文は書いた時点の旧名のまま (テスト名・ファイル名・コマンド例は新しい名前に直した)。 2026-12-15: 複合語の id をハイフン入りに揃えた (`nu-disco`・`deep-house`・`piano-house`・`peak-time`・`big-room`・`melodic-dubstep`・`prog-house`・`j-core`。ハイフン無しの名前は別名で残す。docs/new_genres.md N8 の追記)。

`examples/` の生成例 (`gen_*.yaml`)・2 曲組 (`pair_a` / `pair_b`)・手書きの手本 (`neon_highway` / `sunset_drive`) をどう選び、どの数値で確かめたかの記録。耳では聴いていないので、「良い」の根拠は全て下の指標。

現在の生成例は 2026-12-11 の作曲アルゴリズム (和音化、転回形 `chord_near`、ロール、転調の型、可変長リバースシンバル、チャイム、音色の揺らぎ、ユーロビートの `riff` / `lead_wide`、主旋律の音色替え `lead_alt`、ダブステップの構成、マスターの EQ のブーストなし の後) で、9 ジャンルすべてを各 12 シードから選び直したもの。techno・deephouse・dubstep の例はこのとき初めて作った。作曲アルゴリズムを変えたら、下の手順で選び直す。

10 ジャンルの `gen_*.yaml` は、強弱の処理 (`sound/expression.rs`)、展開の直前の合いの手のオケヒ (docs/sound_design.md「展開の直前の合いの手」)、主旋律の層、ドラムの部品の変種・刻みの変種 (docs/sound_design.md「ドラムの部品の変種」「ドラムの刻みの変種」)、上物の音色の型 (docs/sound_design.md「上物の音色の候補」)、エフェクトのチェーンの型 (docs/sound_design.md「エフェクトのチェーンの型」。変わるのはチェーンとそれに付くオートメーションだけ) の後に、同じ seed (下の表) で書き出し直した (選び直してはいない。下の表の数値は選んだ時のもの)。

## 選び直す手順

```sh
cargo build --release
# 1. 各ジャンル N シードを作曲・描画して、点数の高い順に表にする (ジャンルごとに並列。ジャンル数 × N 曲を描画する)
EX_SEEDS=12 cargo test --release -- --ignored examples_report --nocapture > report.md
#    または、generate で書き出した譜面をまとめて同じ表にする (2026-12-11 はこちら。9 ジャンル × 12 シード)
for g in deep-house piano-house peak-time big-room uplifting melodic-dubstep chiptune eurobeat synthwave nu-disco psytrance prog-house euphoric j-core; do
  for n in $(seq 1 12); do ./target/release/infinity-bgm-cli generate --genre $g --seed $n -o /tmp/ex/${g}_$n.yaml; done
done
EX_FILES=$(ls /tmp/ex/*.yaml | paste -sd, -) cargo test --release -- --ignored examples_report --nocapture
# 2. 表を見て、ジャンルごとに 1 曲選ぶ (下の「基準」)。決めたら書き出す
./target/release/infinity-bgm-cli generate --genre piano-house --seed 1 -o examples/gen_pianohouse.yaml   # 他のジャンルも同様
# 3. 2 曲組: pair_a を決め、--after で pair_b の候補を数シード作って同じ表で比べる
./target/release/infinity-bgm-cli generate --genre piano-house --seed 22 -o examples/pair_a.yaml
for n in 1 2 3 4 5 6 7 8 9 10; do
  ./target/release/infinity-bgm-cli generate --genre peak-time --seed $n --after examples/pair_a.yaml -o /tmp/pb_$n.yaml
done
EX_FILES=/tmp/pb_1.yaml,/tmp/pb_2.yaml,... cargo test --release -- --ignored examples_report --nocapture
./target/release/infinity-bgm-cli generate --genre peak-time --seed 2 --after examples/pair_a.yaml -o examples/pair_b.yaml
# 4. 検証 (下の「検証」)
./target/release/infinity-bgm-cli render examples/gen_pianohouse.yaml -o /tmp/gen_pianohouse.wav    # peak / rms / NaN を表示
./target/release/infinity-bgm-cli mix examples/pair_a.yaml examples/pair_b.yaml --transition all --excerpt 8 -o /tmp/pair.wav
```

`EX_FILES=a.yaml,b.yaml` を付けると、作曲せずにその譜面 (手書き含む) を同じ指標で出す。実装は `crates/compose/src/compose/tests/reports/examples.rs` の `examples_report`。

## 指標と点数

表の列 (どれも最終的な譜面から計算する。`crates/compose-std/src/compose/stats.rs`):

| 列 | 中身 |
|---|---|
| dim / sus (数) | 減三和音を含むコード (dim・dim7・m7b5) / sus2・sus4・7sus4 の曲全体の数 (`chord_colors`) |
| 小節 (長さ) / 構成の型 | 小節数と長さ (分:秒) / セクション名を構成の記号 (I = イントロ、V = ヴァース、Bu = ビルド、D = ドロップ・サビ、Br = ブレイク、C = ブリッジ・C メロ、Q = 落ちサビ・静かなドロップ、R = リフ、A / B = A / B メロ、TA / TB = 主題 A / B、O = アウトロ) + 小節数に縮めたもの |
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

2 度・同音の目標値は [compose.md](compose.md) の「検証」にあるジャンル平均の目安の中央。点数は候補を絞るためのもので、最後は人が表を見て決める。
techno・deephouse・dubstep は転調しない (genres.md) ので、転調と予兆の 2 点が入らず、点数は 1〜3 点台になる。点数はジャンルの中で比べる。

## 基準

1. 点数の上位から (各ジャンルの上位 3〜5 曲)
2. **素直な進行**: sus・dim / 借用が少ない (目安 8 小節あたり合わせて 1 未満)
3. **暗すぎない**: 長調か、短調なら借用の少ない明るい進行 (トランス・ユーロビート・テクノ・ディープハウスは短調が基本なので短調も可)
4. 最後のドロップが最高音、転調と 2 小節以上前からの予兆 (転調するジャンルだけ)、RMS -17〜-14 dBFS・peak -1.0 dBFS、NaN 0、浮いた音 1% 未満、半音衝突 0 に近い
5. 例の間でキー・テンポ・転調の手法・構成の型・長さ・アウトロの型・ドロップのベースがなるべく被らない。新しい構成の型 (サビ頭・ダブルドロップ・ブリッジ・落ちサビ) を見本として含め、長さは 2 分台〜4 分台を混ぜる
6. ジャンルらしいベース (ハウス = トレシーロ / シンコペ / ポンプ、トランス = ローリング / オフビート、EDM = エレクトロ / 付点 / ギャロップ、ユーロビート = 裏打ち (時々オクターブ / ギャロップ)、チップチューン = 三角波、テクノ = `bass_techno` / アシッド + ランブル、ディープハウス = 裏打ち / キックの間、ダブステップ = ワブル)
7. **編成が一通り入っている**: そのジャンルの特徴的なトラックがあるもの (チャイム `chime_up` / `chime_down`、主旋律の音色替え `lead_alt`、ユーロビートの `riff` / `lead_wide`、テクノの `rumble`、ダブステップの `siren`・`sub`、チップチューンの `chip_fall` など。どの seed にも入るものは見ない)

## 結果 (2026-12-11 の作曲アルゴリズム、各ジャンル 12 シード)

| ファイル | 曲名 | seed | 点 (順位) | キー | BPM | 小節 (長さ) | 構成の型 | 転調 (予兆) | アウトロ | ドロップのベース | 特徴的なトラック | dim / sus (数) | sus・dim / 借用 | 同音 / 2 度 / 6 度以上 | 非和声音 / 浮いた音 | 半音衝突 | 最高音 | RMS / peak (dBFS) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| gen_pianohouse | Burning Candles | 1 | 4.29 (2 位) | A♭ dorian | 125 | 112 (3:35) | setup8 I8 V8 Bu8 D8 Br8 Bu8 D16 Br8 Bu8 D16 O8 | +2 ドミナント (ドミナントペダル + ヒント + ライザー、8 小節前) | beat only | pump | chime_down・lead_alt | 1 / 0 | 0.1 / 0.1 | 0.24 / 0.42 / 0.02 | 0.12 / 0.000 | 0.000 | ○ | -15.9 / -1.0 |
| gen_deephouse | Whispers of the Night | 5 | 2.17 (2 位) | E♭ minor | 120 | 128 (4:16) | setup8 I8 V16 Bu8 D8 Br8 Bu8 D16 V8 Bu8 D16 V8 O8 | なし | beat only | off | chime_down・lead_alt・gap_snare | 0 / 0 | 0.0 / 0.0 | 0.13 / 0.33 / 0.01 | 0.10 / 0.000 | 0.000 | ○ | -15.2 / -1.0 |
| gen_peaktime | Countdown | 3 | 2.22 (2 位) | B♭ minor | 127 | 120 (3:46) | ダブルドロップ: setup8 V16 Bu8 D16 Br16 Bu16 D16 D16 O8 | なし | filter close | techno | chime_down・rumble・kick_sc | 0 / 0 | 0.0 / 0.0 | 0.16 / 0.33 / 0.01 | 0.13 / 0.000 | 0.000 | ○ | -15.7 / -1.0 |
| gen_bigroom | Data Stream | 2 | 4.78 (1 位) | A major | 129 | 96 (2:58) | サビ頭: setup8 D16 V8 Bu8 D16 Br8 Bu8 D16 O8 | +1 トラックドライバー (ヒント + ライザー、8 小節前) | filter close | gallop16 | uplift・kick_sc | 0 / 0 | 0.0 / 0.1 | 0.17 / 0.42 / 0.06 | 0.23 / 0.006 | 0.000 | ○ | -14.7 / -1.0 |
| gen_uplifting | Tale of the Valley | 5 | 4.07 (1 位) | A minor | 137 | 104 (3:02) | setup8 I8 V8 Bu16 D16 Br16 Bu8 D16 O8 | +2 ピボット (ii-V + ライザー、8 小節前) | beat only | roll | chime_down・str | 0 / 1 | 0.1 / 0.2 | 0.20 / 0.33 / 0.05 | 0.13 / 0.000 | 0.000 | ○ | -15.8 / -1.0 |
| gen_melodicdubstep | Shimmering Sanctuary | 6 | 2.75 (1 位) | E major | 141 | 120 (3:24) | サビ頭: setup8 I8 D16 V16 Bu16 D16 Br8 Bu8 D16 O8 | なし | motif + echo | dub_wob_chop | siren・sub・keys | 0 / 0 | 0.0 / 0.0 | 0.07 / 0.41 / 0.08 | 0.18 / 0.000 | 0.000 | ○ | -15.2 / -1.0 |
| gen_chiptune | Colorful Marbles | 1 | 4.48 (1 位) | F♯ major | 156 | 152 (3:53) | ブリッジ 2 回: setup8 I8 TA16 TB16 C16 TA16 TB16 C16 TA16 TB16 O8 | 一時転調 −3 ドミナント (ii-V + ヒント、7 小節前) | half time | (三角波 oct) | chip_fall・lead_alt | 0 / 0 | 0.0 / 0.3 | 0.15 / 0.31 / 0.07 | 0.13 / 0.000 | 0.000 | ○ | -15.9 / -1.0 |
| gen_eurobeat | Song of the Future | 12 | 4.14 (3 位) | G minor | 155 | 160 (4:07) | 落ちサビ → 大サビ: setup8 I8 R8 A8 B8 D16 R8 A8 B8 D16 Q8 D16 D16 R8 O16 | 一時転調 −2 ピボット (ii-V、2 小節前) | cadence kime | oct16 | riff・lead_wide・gtr / gtr2 / gtr_lead・keys | 0 / 0 | 0.0 / 0.1 | 0.20 / 0.32 / 0.03 | 0.13 / 0.000 | 0.000 | ○ | -15.6 / -1.0 |
| gen_synthwave | Colors of the Streets | 7 | 4.19 (1 位) | D♭ mixolydian | 110 | 120 (4:21) | サビ頭: setup8 I8 D16 V8 Bu8 D16 Br16 Bu8 D16 O16 | +2 ピボット (ii-V + ライザー、8 小節前) | strip | sw16 | toms・keys・subdrop | 0 / 1 | 0.1 / 0.1 | 0.04 / 0.27 / 0.16 | 0.10 / 0.000 | 0.000 | ○ | -16.1 / -1.0 |
| gen_nudisco | Ballad of the Streets | 8 | 4.36 (1 位) | E major | 115 | 136 (4:43) | setup8 I8 V8 Bu8 D8 Bu8 D16 Br8 Bu8 D16 V8 Bu8 D16 O8 | +1 ドミナント (ドミナントペダル + ライザー、8 小節前) | beat only | disco | gtr・lead2・keys・subdrop | 0 / 0 | 0.0 / 0.1 | 0.24 / 0.26 / 0.03 | 0.09 / 0.000 | 0.000 | ○ | -15.4 / -1.0 |
| gen_psytrance | The Firewall | 6 | 1.97 (5 位) | D phrygian | 143 | 136 (3:48) | setup8 I16 V16 Bu8 D16 Br16 Q8 D16 D16 O16 | なし | beat only | psy (KBBB) | zap (ズワップ)・shaker | 0 / 0 | 0.0 / 0.0 | 0.21 / 0.25 / 0.02 | 0.12 / 0.000 | 0.000 | ○ | -15.3 / -1.0 |
| pair_a | Boulevard | house 22 | 4.80 | E major → F♯ major | 124 | 128 (4:07) | setup8 I8 V16 Bu8 D8 V8 Bu8 D16 Br8 Bu8 D16 O16 | +2 トラックドライバー (ヒント + ライザー、8 小節前) | filter close | off | | 0 / 0 | 0.0 / 0.0 | 0.08 / 0.41 / 0.00 | 0.09 / 0.000 | 0.000 | ○ | -15.1 / -1.0 |
| pair_b | Sanctuary | techno 2 (`--after pair_a`) | 2.34 (10 シード中 1 位) | E♭ minor (= F♯ major の平行調) | 124 | 128 (4:07) | ダブルドロップ: setup8 I16 V16 Bu16 D16 Br8 Bu8 D16 D16 O8 | なし | motif + echo | techno | rumble | 0 / 0 | 0.0 / 0.0 | 0.11 / 0.40 / 0.00 | 0.11 / 0.000 | 0.000 | ○ | -16.1 / -1.0 |

12 シード × 9 ジャンル (108 曲) はすべて NaN 0・peak -1.0 dBFS・RMS -16.5〜-14.1 dBFS・半音衝突 0 だった。RMS / peak は `render` の表示と `examples_report` で同じ値。

### gen_nudisco (2026-12、ニューディスコの追加時)

ニューディスコを足したときに、上の手順の 1・2 だけ nudisco の 12 シードで行った (他の 9 ジャンルの例は選び直していない。譜面も PCM も変わらない)。12 曲はすべて NaN 0・peak -1.0 dBFS・RMS -16.0〜-15.4 dBFS・半音衝突 0・浮いた音 0・最後のドロップが最高音。

上位は seed 8 (4.36)・4 (4.13)・3 (4.03)・9 (4.02)・1 (3.94)。seed 8 を選んだ理由:

- 点数が 1 位で、sus・dim / 借用が少ない (0.0 / 0.1)。長調 (E major) で明るい。
- 転調 (+1 ドミナント) の予兆が 8 小節前からある。フェイクドロップ (D8) を含む山 3 つの構成で、ヴァースに戻ってから最後のドロップ (グルーヴに戻る型)。
- ドロップのベースがニューディスコ特有の `bass_disco` (16 分のシンコペーションでオクターブを跳ねる)。seed 4 (2 位) は `bass_oct` で 2 度が 0.20 と少なく、seed 3 はドリアンで暗め、seed 9 は sus が 2 個。
- キー E major は gen_melodicdubstep と同じだが、テンポ (115 / 141)・構成・ベースが違うので見本として被らない。アウトロ (beat only) は house・trance の例と同じ。


### gen_psytrance (2026-12、サイケデリックトランスの追加時)

サイケデリックトランスを足したときに、上の手順の 1・2 だけ psytrance の 12 シードで行った (他の 10 ジャンルの例は選び直していない。譜面も PCM も変わらない)。12 曲はすべて NaN 0・peak -1.0 dBFS・RMS -16.1〜-15.0 dBFS・半音衝突 0・浮いた音 0・跳躍後の反行 1.00・最後のドロップが最高音。

点数は 1.72〜2.70 とテクノ並みに低い (転調・彩り・借用が無く、和音が動かないので点が伸びない。ジャンルの様式どおり)。上位は seed 12 (2.70)・8 (2.43)・2 (2.32)・9 (2.24)・11 (2.12)・6 (1.97)。seed 6 を選んだ理由:

- フリギア (D phrygian) で、このジャンルらしい bII の響きがある。seed 12 (1 位) は G major (ゴアの明るい曲で例として少数派)、seed 8・9 はブレイクが無い (ヴァースに戻る / 8 小節)、seed 2・11 は裏打ちの `bass_psy_prog` (プログレッシブ寄り) で KBBB が聴けない。
- ドロップのベースが KBBB (`bass_psy`)。16 小節のブレイク → 落ちサビ (Q8) → ダブルドロップ (D16 D16) で山がはっきりしている。143 BPM でテンポ帯の上側 (フルオン寄り)。
- 同音 0.21・2 度 0.25 は反復の多いジャンルとして自然な範囲。キー D は他の例と被らない。

選んだ理由:

- 全体: 長調系 4 曲 (EDM・ダブステップ・チップチューン・シンセウェーブ)、dorian 1 曲 (ハウス)、短調 4 曲 (ディープハウス・テクノ・トランス・ユーロビート。どれも短調が基本のジャンル)。dim / sus は 9 曲で合わせて dim 1・sus 2、借用は 8 小節あたり 0.3 以下。キーは 9 曲で A♭ / E♭ / B♭ / A / A / E / F♯ / G / D♭ (EDM の A major とトランスの A minor だけ主音が同じ)。長さは 2:58〜4:21。転調する 6 曲の手法はドミナント・トラックドライバー・ピボット (2 曲)・一時転調 (チップチューン −3 ドミナント・ユーロビート −2 ピボット)
- ハウス (seed 1): 1 位の seed 9 (4.38、B♭ major、落ちサビ) はドロップのベースが `bass_off16` でハウスの型 (トレシーロ / シンコペ / ポンプ) でなく、キーもテクノの B♭ と被る。seed 1 はポンプのベース、チャイム・`lead_alt` が入り、8 小節前からの予兆付きの転調。dim 1 は経過和音
- ディープハウス (seed 5): 点数は 1〜4 位が 2.14〜2.21 で差が小さい。1 位の seed 1 (A♭ minor、4:32) はハウスと主音が同じ。seed 5 は裏打ちのベース、チャイム・`lead_alt`・ギャップのスネアが入り、ヴァースを挟む長い構成 (4:16)
- テクノ (seed 3): 1 位の seed 2 (B♭ minor) は同じキー・同じベースで、チャイムと `kick_sc` が無い。seed 3 はランブル・チャイム・キックのサイドチェインが揃い、ダブルドロップ (D16 D16) とブレイク 16 小節が入る
- EDM (seed 2): 1 位。長調、サビ頭、トラックドライバーの転調、アップリフター。浮いた音 0.6% (1% 未満)。ギャロップのベース
- トランス (seed 5): 12 シードで転調があるのは 3 曲 (seed 5 / 8 / 9)。seed 5 が 1 位で、ローリングベース・チャイム・ストリングス。seed 8 (sus 2)・seed 9 (跳躍後の反行 0.88、2 度 0.11) より素直
- ダブステップ (seed 6): 1 位。長調 (配信向け)、サビ頭、`dub_wob_chop` のワブル、サイレン・サブ・keys。2 位の seed 8 (A major、落ちサビ) は 2:42 と短く 2 度が 0.51 と多い。落ちサビとダブルドロップの両方がある seed 3 (C minor、4:18) は 10 位
- チップチューン (seed 1): 1 位 (seed 6 と同点)。ブリッジ (C16) が 2 回入る型、`chip_fall`・`lead_alt`、一時転調 (−3 に行って戻る)。seed 6 は `lead_alt` が無い。前の例の seed 2 は今の版では `lead_alt` が入らない
- ユーロビート (seed 12): 1 位の seed 10 (E minor、サビ頭) と 2 位の seed 6 (B minor) は落ちサビが無い。seed 12 は落ちサビ → 大サビ 2 回 (Q8 D16 D16) の型で、`riff`・`lead_wide`・ギター 3 本・keys が揃う (`riff` / `lead_wide` はどの seed にも入る)
- シンセウェーブ (seed 7): 前回 (seed 1〜12 から選んだ) と同じ手順で確かめ、今も 1 位。譜面は前回の書き出しとバイト単位で同じなので書き換えていない
- 2 曲組: ジャンルごとのテンポ域 (house 120〜128・trance 134〜142) の後は house → trance の組が重ねる繋ぎにならない (`--after` で 10 BPM 離れている注意が出る) ので、B を techno (124〜132) にした。A は前回と同じ house seed 22 (今の版では E major → F♯ major のトラックドライバー、4:07)。B は `--after` の 10 シード (どれも転調なし) の 1 位 seed 2。キーは A の最後のキー (F♯ major) の平行調、テンポ差 0 BPM

## 手書きの曲

同じ表 (`EX_FILES`) の数値:

| ファイル | 点 | キー | dim / sus (数) | sus・dim / 借用 | BPM | 小節 (長さ) | 構成の型 | 転調 (予兆) | アウトロ | ドロップのベース | 同音 / 2 度 / 6 度以上 | 跳躍後の反行 | 非和声音 / 浮いた音 | 半音衝突 | 最高音 | RMS / peak |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| neon_highway | 4.32 | F major → G major | 1 / 2 | 0.3 / 0.1 | 144 | 88 (2:26) | I8 V16 Bu8 D16 Br8 Bu8 D16 O8 | +2 sus4→V7 (ii–V + V のペダル + ライザー、4 小節前) | strip | roll | 0.07 / 0.47 / 0.01 | 1.00 | 0.17 / 0.005 | 0.000 | ○ | -16.5 / -1.5 |
| sunset_drive | 2.66 | B♭ major | 0 / 2 | 0.2 / 0.0 | 142 | 80 (2:15) | I8 V16 Bu8 D16 Br8 D16 O8 | なし | motif + echo | tresillo | 0.07 / 0.41 / 0.00 | 1.00 | 0.14 / 0.000 | 0.000 | ○ | -16.2 / -1.0 |

RMS / peak は 2026-12-11 の `render` の値 (マスターの EQ を直した後)。機能見本の 2 曲は fx_showcase -15.9 / -1.6、genre_sounds -18.1 / -1.8
(genre_sounds は音の聴き比べを並べた見本で、直す前から -18.0。-17 dBFS を下回るが、曲ではないので音量は揃えていない)。
2026-12 (ニューディスコの追加時) に genre_sounds も揃えた: 41〜48 小節にニューディスコの音色を足し (-18.1 → -17.6 dBFS、peak -1.6)、マスターの音量を 1.0 → 1.2 にして天井 (`ceiling: -1.0`) を付けた → RMS -16.1 / peak -1.0 dBFS (ニューディスコの 8 小節だけでは -14.7)。EQ は上げていない。

- マスターの EQ (2026-12-11): 決まり「マスターの EQ はブーストしない」(sound_design.md) に合わせ、手書きの 4 曲のマスターの eq からブーストを外した。
  neon_highway・sunset_drive・genre_sounds は `mid2: 1, mid2_freq: 3000` (3 kHz +1 dB) を、fx_showcase は `low: 1, high: 1` を削った (hp 25 Hz と
  300 Hz −1 dB のカットは残す)。RMS の変化は −0.1〜−0.4 dB (fx_showcase -15.5 → -15.9、genre_sounds -18.0 → -18.1、neon_highway -16.4 → -16.5、
  sunset_drive -16.2 → -16.2)。トラックの eq のブースト (リードの 3 kHz +2 dB など) は決まりの対象外なので残した。
  `tests/fixtures/neon_highway.yaml` のマスター (`low: 1.0, high: 1.5`) は、render / dj のテストが PCM の値に依存するので直していない

- 新しい決まり (セクションは 8 / 16 / 32 小節で 8 の倍数 + 1 小節目から、dim は 4 小節ブロックの最後の小節の後半 2 拍の経過和音だけ、sus はドロップ・サビの前後だけ) に、2 曲とも直さずに合っている。セクションはどちらも 8 / 16 小節で、1・9・25・33・49・57 (・65・81 / 73) 小節目から
- 和音の彩りは、neon_highway が 24 小節目の最後の 2 拍の経過和音 `1#(dim)` (I → ii を半音で繋ぐ) と、ドロップ直前の sus4 (32 小節目、64 小節目の転調の準備 `6(7sus4) 6(dom7)`) だけ。sunset_drive は dim なし、sus4 はドロップ直前の 2 小節 (32・56) の前半だけ
- sunset_drive の点数が低いのは転調が無い (−2) ため。同音が 0.07 と目安 (0.18) より少ないのは、リフを同音連打ではなく分散和音 + 経過音で作ったため
- neon_highway の浮いた音 0.005 (0.5%) は場所を特定していない (`NCT_DEBUG` は生成曲用)

## 検証 (この版)

- 生成例 9 曲・2 曲組・手書き 2 曲 (13 曲) は上の表のとおり NaN 0、RMS -16.5〜-14.7 dBFS、半音衝突 0、浮いた音は neon_highway の 0.5%・gen_bigroom の 0.6% 以外 0。生成例と 2 曲組の peak は全曲 -1.0 dBFS
- `mix pair_a pair_b --transition all --excerpt 8` (2026-12-11): 全 7 種で NaN 0、peak 0.881 (クリップなし)、拍ずれ 0.00 ms (long_mix は 64 個・filter_sweep は 32 個のキックで比べた最大、カット系は B の入り)。テンポは 124 → 124 BPM で伸縮なし
- `mix neon_highway sunset_drive --transition all --excerpt 8` (2026-12-11、マスターの EQ を直した後): 全 7 種で NaN 0、peak 0.689、拍ずれ 0.00 ms (以前の音からの検出では long_mix が 103 ms と出ていた。下記)
- 生成例を順に繋ぐ `mix` (以前は 5 曲で 35 回) は、2026-12-11 には測っていない
- long_mix の帯域の時間配分を変えた後 (2026-12-14。低域 1 拍 → 半拍、高域 1 小節 → 2 拍、中域 1 小節 → 6 拍で最後の 1 拍は 2.5 倍の速さ。8 小節のとき):
  `mix --transition long_mix --excerpt 8` を前後で比べた。pair_a → pair_b (16 小節、124 BPM、伸縮なし) は peak 0.966 → 0.966・NaN 0・拍ずれ 0.00 ms (64 個)、
  繋ぎの間の 1 拍ごとの全帯域 RMS の最小 -17.3 → -17.5 dB (前の 4 拍 -15.2)、サンプル間の差の最大 0.405 → 0.349。
  neon_highway → sunset_drive (8 小節、伸縮 A -0.7% / B +0.7%) は peak 0.714 → 0.714・拍ずれ 0.00 ms (32 個)、全帯域 RMS の最小 -19.3 → -19.4 dB、
  最後の 1 拍の差の最大 0.206 → 0.193 (段差なし)。中域の 1 拍ごとの RMS は入れ替えの早まった 27〜28 拍目で 1〜2 dB 下がる。
  2 曲の低域が両方 10% を超える時間は 0.61 → 0.30 拍。`play --device null --stop-after 3 --transition long_mix --seed 11`: long_mix 3 回、underrun 0

### 拍ずれの指標

`mix` の拍ずれ (`dj::verify_alignment`) は、音からは検出せず、譜面のキック位置とデッキの読み出し位置から直接計算する。重なる種類 (long_mix / filter_sweep) は、トランジション中の B の各キックが鳴る瞬間 (デッキ B の読み出し位置がキックのフレームを過ぎた瞬間) の A の拍位置 (デッキ A の読み出し位置) と、そのキックの B の拍位置の差を 1 拍で割った余り。付点 8 分や 3-3-2 の裏のキックも自分の拍位置ごと比べるので、グリッドが揃っていればずれは 0 (16 分のグリッドに乗らないキックは数えない)。カット系は、B が入った瞬間の B の拍位置と、開始直前の A の位置から A のテンポで延ばした拍位置の差。テスト `dj::tests::detects_shifted_entry` で、デッキ B の読み出しをわざと ±10 ms ずらすと全種類 (roll のループ長 1 / 2 / 4 を含む) で 10 ms ± 0.5 ms と出ることを確かめている。

以前は、キックだけにした 2 曲をデッキ片方ずつ無音にしてミックスし、出力のアタック位置を比べていた。この方法には 2 つの誤りがあった:

- A のキックが拍の上にあることを前提に「B の各キックと最寄りの A のキック」を比べていたので、ミックス区間に付点 8 分のキメなど裏のキックがあると、ほぼ 1/4 拍のずれとして数えた (neon_highway → sunset_drive の long_mix で 103 ms。neon_highway の 80 小節目のキメ。展開直前の 3-3-2・付点のキックでも同じことが起きる)。実際のずれではない (新しい計算で 0.00 ms)
- アタック検出のしきい値 (全体の最大に対する固定値) が、フェード中の小さいキックや余韻の長い big room のキックで胴鳴りの波打ちを拾った (pair_a → pair_b の long_mix 62 ms、gen_pianohouse → gen_bigroom 55 ms。main で「この先 50 ms の山の 50 %」に直した後は 1 ms 未満)。しきい値を実測で合わせるだけの方法は脆いので、検出そのものをやめた

新しい計算はデッキの位置 (DJ エンジンの拍の計算) を見るので、描画した PCM の中でキックが譜面どおりの位置に鳴っているかは見ない (そこは render のテストで見る)。

### proghouse (2026-12、プログレッシブハウスの追加時。gen_proghouse.yaml はまだ書き出していない)

上の手順の 1 だけ proghouse の 12 シードで行った。12 曲はすべて NaN 0・peak -1.0 dBFS・RMS -16.9〜-14.4 dBFS・半音衝突 0・浮いた音 0・最後のドロップが最高音・転調無し。点数は 1.91〜2.59 (転調・借用が少なく、テクノ・サイと同じく低め)。上位は seed 9 (2.59)・2 (2.54)・4 (2.32)・1 (2.31)・12 (2.25)。

例の曲の候補は **seed 4** (D minor、125 BPM、144 小節 4:36、setup8 I16 V16 Bu16 D16 Br16 Q8 D16 D16 O16、ドロップのベースはトレシーロ、RMS -16.1)。理由:

- ヴァース 16 + ビルド 16 + ドロップの前半 8 で、プラックのフィルタが 25〜64 小節の 40 小節かけて開く (このジャンルの聴きどころ)。イントロ 16 小節・ブレイク 16 小節・落ちサビ → ダブルドロップで山がはっきりしている。
- seed 9 (1 位) は Bb major でヴァースが 8 小節 (開く区間が短い)、seed 2・12 はサビ頭 (イントロの直後にドロップ) で、ゆっくり開く型の見本にならない。

### jcore (2026-12、J-core の追加時。gen_jcore.yaml はまだ書き出していない)

上の手順の 1 だけ jcore の 12 シードで行った。12 曲はすべて NaN 0・peak -1.0 dBFS・RMS -15.6〜-14.2 dBFS・浮いた音 0・半音衝突 0・最後のドロップが最高音。点数は 2.02〜4.03。上位は seed 3 (4.03)・2 (3.95)・7 (3.90)・11 (3.69)・1 (2.74)。

例の曲の候補は **seed 3** (B minor、167 BPM、176 小節 4:12、setup8 V16 Bu16 D16 Br16 Bu16 D16 Br16 Bu8 D16 D16 O16、ドロップのベースは `bass_off_oct`)。理由:

- 12 曲でいちばん長く (ほかは 2:14〜2:41)、ブレイク 2 回 (57〜72・105〜120 小節。FM エレピの主題) とダブルドロップ (129〜160、+2 半音の転調) がそろう。ドロップ (41〜56) で FM ブラスの裏のスタブ・FM リード・FM ベルのアルペジオ・8 分裏のオクターブ跳躍の FM ベースが全部聴ける。
- seed 2 (2 位) は 2:28 と短くブレイクが 8 小節。seed 7 は 2:38 でブレイク 1 回。

### hardstyle (2026-12、ハードスタイルの追加時。gen_euphoric.yaml はまだ書き出していない)

上の手順の 1 だけ hardstyle の 12 シードで行った。12 曲はすべて NaN 0・peak -1.0 dBFS 以下・RMS -15.6〜-14.4 dBFS (高域の直しの前の値。直した後は全体に 0.3〜0.7 dB 低い)・浮いた音 0、半音衝突は seed 5 の 0.002 以外 0、最後のドロップが最高音は seed 8 以外。点数は 1.66〜4.02。上位は seed 2 (4.02)・11 (3.95)・7 (3.81)・4 (3.55)・6 (3.52)。

例の曲の候補は **seed 2** (Eb minor、151 BPM、136 小節 3:36、setup8 I8 V8 Bu16 D16 Br32 Bu16 D16 O16、ドロップのベースは `bass_rev`)。理由:

- 「ブレイクの静かな主題 (57〜88 小節、32 小節のピアノ) → ビルド (89〜104) → クライマックス (105〜120)」の形がそのまま出る。17〜24 小節はキックとリバースベースだけのミッドイントロ、41〜56 小節が最初のクライマックス (4 小節ごとのキックのフィル)。一時転調 (-2 半音) も入る。
- seed 11 (2 位) は 2:44 と短く、ブレイクが 16 小節。seed 7 はイントロの直後にドロップ (サビ頭) で、ミッドイントロ → クライマックスの見本にならない。

