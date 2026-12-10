# 音作りの早見表 (作曲担当向け)

音色プリセットとエフェクトチェーンの組み合わせ例。プロパティの意味と既定値は README の「音源」「エフェクトチェーン」を参照。数値は出発点で、曲ごとに調整する。チェーンは **上から順に信号が流れる**。

作曲アルゴリズム (`src/compose/sound.rs`) が実際に使っている組み合わせは、後半の「作曲が使う音色とチェーン」にまとめた。

全体の方針:

- 低域を持つのはキック・ベースだけにして、それ以外は `eq` の `hp` で 100〜300 Hz 以下を切る (濁り防止。負荷もほぼ無い)
- キックとぶつかるパート (ベース・パッド・コード・リード) にはサイドチェインを掛ける。拍で形を決めたいなら `duck`、自然に追従させたいなら `comp` の `source: kick`
- 空間系 (`delay` → `reverb`) はチェーンの最後。リバーブには `lowcut` (200〜400 Hz) を入れて低域を濁らせない
- リバーブはトラックごとに負荷が掛かる (1 本で 3 分あたり約 0.15〜0.2 秒) ので、1 曲で 4〜6 本までを目安にする
- `haas` はモノで打ち消すので、キック・ベース・主役のリードには使わない (作曲アルゴリズムは使っていない)

## サイドチェインの閾値の決め方

`comp` の検出は source トラックの **ピーク** で行う。合成キック (`kind: kick`、`eq` で low +2) のピークはほぼ 0 dBFS なので、キックの頭で下げたい量 (ゲインリダクション、GR) から閾値を逆算する:

```
threshold ≒ キックのピーク (0 dB) − GR / (1 − 1/ratio)
```

| 狙い | ratio | threshold | 例 |
|---|---|---|---|
| ベースを 10 dB 下げる | 8 | -11 | アタック 1 ms、リリース 120 ms |
| パッドを 6 dB 下げる | 4 | -8 | リリース 200 ms |
| EDM のコードを 9 dB (ポンピング) | 6 | -11 | リリース 180 ms |
| リードを 3 dB だけ | 3 | -5 | リリース 150 ms |
| ハット / シェイカーを軽く揺らす | 3 | -5 | リリース 80〜100 ms |

threshold を -30 dB のように低くすると GR が 20 dB を超え、次の拍まで戻りきらない (常に潰れた音になる)。キックの音量 (`volume`) は検出に影響しない (volume の前で検出する)。

## リード

| 用途 | 音源 | チェーン |
|---|---|---|
| supersaw リード (trance / EDM) | `preset: supersaw` | `eq` (hp 200, mid2 +2 @ 3 kHz) → `chorus` (sync 4, mix 0.25) → `comp` (source kick, threshold -5, ratio 3) → `delay` (0.75 拍, fb 0.35, mix 0.2, lowcut 400) → `reverb` (size 0.8, mix 0.2, predelay 20, lowcut 250, highcut 8000) |
| big room / ユーロビートのリード | `preset: supersaw`, `unison: 9`, `detune: 0.25`, `osc2: square`, `osc2_level: 0.3`, `osc2_pitch: 12` | `drive` (1.5, mix 0.3) → `eq` (hp 220, mid2 +2 @ 3 kHz) → 揺れ物 → `comp` (source kick) → `delay` → `reverb` (mix 0.16) |
| チップのリード | `preset: chip_lead` (ディレイビブラート入り) | `crush` (bits 7, mix 0.35) → `delay` (0.5 拍, fb 0.25, mix 0.18, pingpong: false) |
| チップのピッチスライド | `preset: chip_square` + `env2: { decay: 0.04 }` + `mods: [{ src: env2, dst: pitch, depth: -1 }]` (下からしゃくる) | (なし) |
| FM ベル | `preset: fm_bell` | `eq` (hp 300) → `delay` (0.75 拍) → `reverb` (size 0.85, mix 0.25, predelay 30) |

## ベース

| 用途 | 音源 | チェーン |
|---|---|---|
| ハウス / トランスの裏打ちベース | `osc: saw, voices: 1, sub: 0.5` + filter lp (cutoff 400, env 2.5) | `drive` (amount 2, mix 0.3) → `eq` (hp 35, mid -3 @ 300 Hz) → `comp` (source kick, threshold -11, ratio 8, attack 1, release 120) |
| サブベース | `preset: sub_bass` | `eq` (hp 30) → `comp` (source kick, threshold -11, ratio 8, release 150) |
| reese | `preset: reese` | `drive` (amount 3, mix 0.5) → `eq` (hp 35, lp 5000) → `phaser` (sync 8, depth 1, mix 0.3) → `comp` (source kick, threshold -14, ratio 8) |
| acid (303) | `preset: acid`。アクセントは `@120` など強いベロシティ、スライドはタイ `~` | `drive` (amount 3, mix 0.5) → `eq` (hp 40) → `comp` (source kick) → `delay` (0.75 拍, fb 0.3, mix 0.12, lowcut 500) |
| FM ベース | `preset: fm_bass` | `eq` (hp 35) → `comp` (source kick) |

## コード・パッド・アルペジオ

| 用途 | 音源 | チェーン |
|---|---|---|
| パッド | `preset: pad` | `eq` (low -3 @ 250 Hz, hp 180) → `chorus` / `phaser` / `flanger` → `comp` (source kick, threshold -8, ratio 4, release 200) → `reverb` (size 0.8〜0.9, mix 0.28, predelay 30, lowcut 200, highcut 7000) → `width` (1.3) |
| ハウスのスタブ | `preset: stab` | `eq` (hp 200) → `flanger` (sync 16, feedback 0.45, mix 0.3) → `comp` (source kick, threshold -7) → `delay` (0.75 拍, mix 0.15) |
| プラック / アルペジオ | `preset: pluck` | `eq` (hp 250) → `notepan` (alternate, depth 0.35) → `comp` (source kick, threshold -5) → `delay` (0.75 拍, fb 0.4, mix 0.22, lowcut 400) |
| エレピ / オルガン | `preset: fm_epiano` / `preset: organ` | `eq` (hp 150〜200, mid2 -2 @ 500〜600 Hz) → `tremolo` (sync 0.5〜2, depth 0.2〜0.3, phase 0.5) → `comp` (source kick) → `delay` / `reverb` (size 0.6〜0.8, mix 0.2) |
| 撥弦 (ギター / ハープ風) | `preset: ks_pluck` | `eq` (hp 200) → `notepan` (alternate) → `delay` (0.5 拍, mix 0.2)。`haas` (time 12, mix 0.5) で広げても良いがモノラル互換に注意 |

## ドラム

| 用途 | 音源 | チェーン |
|---|---|---|
| キック | `kind: kick` | `eq` (low +2 @ 80 Hz, mid -3 @ 350 Hz, hp 30)。サイドチェインの検出元になる。中央・ドライ |
| スネア / クラップ | `kind: snare` / `clap` | `eq` (hp 200) → `reverb` (size 0.45, damp 0.6, mix 0.15〜0.2, predelay 12, lowcut 300, highcut 8000) |
| ハット | `kind: hat`, `attack: 0.001` | `eq` (hp 500, high -2 @ 10 kHz) → `notepan` (alternate, depth 0.25) |
| ライド / パーカッション | `kind: ride` / `tom` | `eq` (hp 150〜500) → `notepan` (random, depth 0.6) → `delay` (0.75 拍, fb 0.25, mix 0.15) |
| ライザー | `kind: riser` | `eq` (hp 300) → `phaser` (freq を 400 → 6000 Hz にオートメーション) → `delay` (0.5 拍, fb 0.3) → `reverb` (size 0.9, mix 0.3) |
| ダウンリフター | `kind: fall` | `eq` (hp 200) → `delay` (1 拍, fb 0.45, mix 0.35) → `width` (1.5) |

## マスター

`eq` (hp 25, mid -1 @ 300 Hz, mid2 +1 @ 3 kHz) → `comp` (threshold -10, ratio 2, attack 10, release 200) → (必須のリミッタ)。DJ 風の遷移には `filter` を最後に置いて `fx.filter.cutoff` をオートメーションする。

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

---

## 作曲が使う音色とチェーン (`src/compose/sound.rs`)

`generate` が書き出す譜面の音作り。音色は `preset` を土台にして、ADSR (常に書き出す) と主要な上書き (フィルタ、ユニゾン、`mods`) を書く。曲ごとの選択は、メロディとは別の乱数系列で決める (同じシードならメロディは音作りの変更の影響を受けない)。

### 曲ごとに変わるもの

| 項目 | house | trance | edm | eurobeat | chiptune |
|---|---|---|---|---|---|
| リード | fm_epiano (ピアノ) / organ / fm_bell | supersaw / supersaw + 矩形波 | supersaw 9 + 矩形波 1 oct 上 + drive / chip_lead + PWM / FM ブラス | supersaw + 矩形波 / supersaw | chip_lead (しゃくりの有無) |
| ベース | 鋸歯状波 + sub / acid / fm_bass | 鋸歯状波 + sub / fm_bass | reese / 鋸歯状波 + drive / fm_bass | オクターブ (鋸歯状波) / fm_bass | 三角波 |
| コード | stab / organ / fm_epiano (リードと別の鍵盤) | ゲート: supersaw / pad | pluck / stab | ブラス | (なし) |
| アルペジオ | (なし) | pluck / fm_bell | pluck / fm_bell | ks_pluck (ハープ) / 三角波 | パルス 12.5% |
| 揺れ物 (パッド・コード・リード共通) | flanger / phaser / chorus | chorus / flanger / phaser | 同左 | chorus / phaser | (なし) |
| リードのディレイ | 0.75 / 0.5 / 1.5 拍 | 同左 | 同左 | 同左 | 0.5 / 0.75 拍 (エコー) |
| ホールの大きさ | 0.78 / 0.85 / 0.92 | 同左 | 同左 | 同左 | (リバーブなし) |
| ビットクラッシュ | | | | | 6 / 7 / 8 bit |

### パート別のチェーン

| パート | チェーン | 配置 |
|---|---|---|
| kick | `eq` (low +2 @ 80, mid -3 @ 350, hp 30) | 中央・ドライ。サイドチェインの検出元 |
| clap / snare | `eq` (hp 200) または `filter` (hp、ビルドで開く) → `reverb` (ルーム) | 中央。ビルドのロールでリバーブを深くする |
| hat / ohat | `eq` (hp 400〜500, high -2 @ 10 kHz) → `notepan` (hat のみ alternate 0.25) | hat +0.15 / ohat -0.2 |
| perc | `eq` (hp 150) → `notepan` (random 0.6) → `delay` | ノートごとにランダム |
| shaker (house) | `eq` (hp 600) → `comp` (source kick, 3 dB) | -0.35 |
| crash | `eq` (hp 300, high -2) → `width` (1.4) | -0.15 |
| riser | `eq` → `phaser` (掃引) → `delay` → `reverb` (0.9) | 中央 |
| fall | `eq` → `delay` (1 拍) → `width` | 中央 |
| bass | (`drive`) → `eq` (hp 35、サブと分けるときは hp 110) → (`phaser`) → `comp` (source kick、ratio 8、attack 1、リリースはテンポから。下記) → (acid のみ `delay`) | 中央・ドライ |
| sub (40% の曲) | `preset: sub_bass` → `eq` (hp 30, lp 200) → `duck` (source kick, depth 0.85, release 0.8 拍) | 中央・ドライ。ベースの配置を写す (follow: root、2 オクターブ下)。ベースが裏打ちだけなら持続音 (`bass_sus`) にしてキックでうねらせる |
| kick_sc (trance / EDM の 50%) | キックと同じ音源、volume 0 | ゴーストキック。ブレイクでも鳴らし、キックの無い区間でパッドのポンピングを続ける |
| pad | 曲ごとに選ぶパッド系プリセット → `eq` (hp 180, low -3) → 揺れ物 → `reverb` (ホール) → `duck` (source kick (kick_sc があればそちら)、depth: EDM 0.7 / trance 0.6 / house 0.45 / 他 0.3、release 0.9 拍) → `width` (1.3) | ブレイクで reverb 0.45・width 1.7。duck をリバーブの後に置くので残響ごとポンピングする |
| pad2 | 高域のパッド (air / glass / choir / string から pad と別のもの) → `eq` (hp 400) → `chorus` → `duck` (pad の 0.7 倍) → `width` (1.6) | volume 0.08、1 オクターブ上。ブレイク・ドロップの山の 4 小節・アンビエントのアウトロ |
| chords | `eq` (hp 200〜250) → 揺れ物 / `tremolo` → `comp` (3〜9 dB) → `delay` (0.75 拍) または `width` (ゲート) | -0.15 |
| arp | `eq` → `notepan` (alternate 0.35) → `comp` (4 dB) → `delay` (ピンポン) | ビルドでディレイを深く |
| lead | `eq` (hp 150〜300, mid2 +2 @ 3 kHz) → (`drive` / `crush` / `tremolo`) → 揺れ物 → `comp` (3〜5 dB) → `delay` (ピンポン) → `reverb` | 中央。ドロップ最後の小節でディレイを投げる |
| lead2 | `eq` (hp 400, high -2) → `comp` → `delay` (0.5 拍) | +0.25 |
| keys | `eq` → `chorus` → `comp` → `delay` → `reverb` (mix 0.3、ブレイクで 0.38) | -0.1 |
| vox (eurobeat) | `eq` → `chorus` → `comp` → `delay` → `reverb` (プレート風) | 中央 |
| master | `eq` (hp 25, mid -1 @ 300, mid2 +1 @ 3k) → `comp` (2:1, -10 dB) → リミッタ | |
| chiptune | lead / pulse2: `crush` (+ lead は `delay` のエコー)、arp: `crush` → `notepan`、tri: `eq` (hp 35) | Pulse1 -0.2 / Pulse2 +0.3。サイドチェイン・リバーブなし |

リバーブは 1 曲 5〜6 本 (clap・snare・riser・pad・lead・keys か vox)。

### パッドのプリセット

`pad` を土台にした 8 種 (`src/synth.rs`)。作曲は曲ごとに 1 つ (ハウス: warm / string / pwm / pad、トランス: pad / sweep / string / warm、
EDM: pad / pwm / sweep / dark、ユーロビート: string (2 倍) / pad / choir / pwm) と、高域の重ね (`pad2`、air / glass / choir / string から、
ハウス 50% / トランス・EDM・ユーロビート 75%) を選ぶ。

同じ 3 和音 × 4 小節を描いたときの、`pad` との RMS の差と描画負荷の比 (`cargo test --release -- --ignored preset_report --nocapture`):

| preset | 内容 | RMS (pad 比) | 負荷 (pad 比) |
|---|---|---|---|
| `pad` | (基準) -10.1 dBFS | 0 | 1.0 |
| `warm_pad` | saw × 5、ローパス 1.1 kHz、アタック 0.8 秒 | +0.2 dB | 1.0 |
| `string_pad` | saw × 4、ローパス 3.2 kHz、ディレイビブラート | +0.2 dB | 0.86 |
| `choir_pad` | パルス × 3 + 1 oct 上の三角波、バンドパス (声のアー風) | -1.1 dB | 1.17 |
| `glass_pad` | FM (比 2)、env2 で変調指数を減らす。鐘の倍音が長く残る | +1.0 dB | 1.94 |
| `sweep_pad` | saw × 5、フィルタエンベロープで 2 秒かけて開き、16 拍周期の LFO で開閉 | +0.2 dB | 1.02 |
| `dark_pad` | 三角波 × 3 + sub、ローパス 900 Hz | +0.7 dB | 1.05 |
| `pwm_pad` | パルス × 2、LFO でパルス幅を揺らす (PWM) | +1.0 dB | 0.88 |
| `air_pad` | saw × 4 + ノイズ、ハイパス 300 Hz (息・空気感) | -2.5 dB | 0.85 |

どれも ±3 dB 以内・負荷 2 倍以内 (テストで確認)。

### キックのサイドチェインとポンピングの計測

`cargo test --release -- --ignored pump_report --nocapture` (`PUMP_SEEDS` で曲数): ドロップのキックの直後から 1/8 拍ごとに、
トラックのチェーンありとサイドチェインを外したもののレベル差 (dB) を平均する。

ベースの `comp` のリリースはテンポから決める: キックと同じ拍に音があるパターン (8 分・16 分・持続音) は 1 拍の 0.35 倍、
裏打ちだけのパターンは 0.25 倍で浅め (裏打ちはそもそもキックと重ならない)。ユーロビートのオクターブベースは 0.3 倍。

| トラック | 変更前 (キックの直後 / 1/8 拍 / 7/8 拍) | 変更後 |
|---|---|---|
| ベース (キックと重なるパターン) | -5 / -5 / -0.5 dB | -7〜-8 / -8 / -1.5 dB (EDM の持続音・reese は -9〜-10.5、7/8 拍で -2.4) |
| ベース (裏打ちだけ) | -2 / -5.5 / ~0 dB | -0.7 / -2.2 / -0.1 dB (意図して浅く) |
| サブ (新規) | (なし) | -7.4 / -6.4 / 0 dB (6/8 拍で戻る) |
| パッド | -1〜-1.5 dB (設計の 6 dB に届かない: comp がリバーブの前で、残響が埋めていた) | duck をリバーブの後へ: house -2.9、trance -4.5、EDM -5.7、ユーロビート -2.0 dB (旧 depth)。その後 depth を 0.45 / 0.6 / 0.7 / 0.3 に深くした |
| コード (EDM の pluck) | -5〜-6 dB | 同じ |
| コード (ユーロビート) | -0.5 dB | 同じ (浅いまま) |

キックと同じ拍に音があるベースパターン: `bass_roll16` (16 分のローリング、トランス)、`bass_pump` (8 分、ハウス)、
`bass_sus` (全音符の持続音、EDM・サブ)。
