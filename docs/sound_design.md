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
| ユーロビートのシンセリフ (16 分) | `preset: euro_hyper_saw` (saw × 7 + 1 oct 上の矩形波 + ノイズ、A 1 ms・D 150 ms・S 0.6・R 50 ms、フィルタエンベロープ +1.3 oct / 80 ms)、ベロシティ → カットオフ | `drive` (2.5, mix 0.45) → `eq` (hp 250, mid2 +2 @ 3 kHz) → 揺れ物 (0.35) → `comp` (source kick, 3 dB) → `delay` → `reverb` (mix 0.12, predelay 10) |
| チップのリード | `preset: chip_lead` (ディレイビブラート入り) | `crush` (bits 7, mix 0.35) → `delay` (0.5 拍, fb 0.25, mix 0.18, pingpong: false) |
| チップの PWM | `preset: chip_pwm_lead` (LFO で 10〜40%) / `chip_pwm_sweep` (発音ごとに 50% → 12.5%、`pw_steps: 8`) / `chip_duty_cycle` (ノートごとに 1/8 刻みで切り替え) | `crush` → `delay` (リード)。下の「チップチューンの PWM」 |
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
- **eurobeat**: 16 分のシンセリフを歪ませた supersaw (`euro_hyper_saw`) で、ブラス系のコード、ベースは裏打ち (時々 8 分 / 16 分のオクターブ・ギャロップ)、ハットは C C O - (16 分でクローズ 2 つ・短いオープン・休み)。リバーブは控えめ
- **chiptune**: `chip_square` / `chip_lead` + `crush`、ドラムは `noise: lfsr`。リバーブは使わず、短いディレイと notepan / autopan で広げる。ビブラートは `lfo1` + `delay` (ディレイビブラート)、ピッチスライドは `env2` → pitch

---

## 作曲が使う音色とチェーン (`src/compose/sound.rs`)

`generate` が書き出す譜面の音作り。音色は `preset` を土台にして、ADSR (常に書き出す) と主要な上書き (フィルタ、ユニゾン、`mods`) を書く。曲ごとの選択は、メロディとは別の乱数系列で決める (同じシードならメロディは音作りの変更の影響を受けない)。

### 曲ごとに変わるもの

| 項目 | house | trance | edm | eurobeat | chiptune |
|---|---|---|---|---|---|
| ドラムキット (`kit`) | `house` (909 風) | `trance` | `bigroom` (キックを主音に合わせて tune) | `euro` | `chip` (三角波のキック、ハットは時々 `noise: metal`) |
| パーカッション | コンガ / リム / カウベル | ボンゴ / コンガ風のタム | トライバルタム / リム | カウベル / タンバリン風のハット | (なし) |
| リード | house_piano / house_organ / fm_bell | supersaw / trance_lead | bigroom_lead / FM ブラス | euro_hyper_saw (2/3) / euro_lead / supersaw + 矩形波 | chip_lead / chip_pwm_lead (しゃくりの有無) |
| ベース | house_organ_bass / 鋸歯状波 + sub / acid | trance_rolling_bass / acid (トランス用に明るく) | グロウル (bigroom_growl + drive) / reese / 鋸歯状波 + drive | euro_bass / fm_bass | chip_tri (4 bit 三角波) |
| lead2 (オクターブ上の重ね) | fm_bell | trance_pluck | 細いパルス + ビブラート (従来) | euro_lead | (なし) |
| keys (鍵盤) | (リードが鍵盤なので使わない) | fm_epiano (従来) | fm_bell | euro_piano | (なし) |
| vox (歌メロ・ロングトーン) | choir_pad | string_pad | glass_pad | 矩形波 + ビブラート (従来) | (なし) |
| コード | house_stab / house_organ / house_piano (リードと別の鍵盤) | ゲート: trance_gate / pad | pluck / bigroom_pluck | euro_brass (+ ドロップ頭のオーケストラヒット) | (なし) |
| アルペジオ | (なし) | trance_pluck / fm_bell | pluck | ks_pluck (ハープ) / 三角波 | chip_pulse12 / chip_pwm_sweep |
| パッド | warm / pwm | pad / sweep | dark / glass | string (2 倍) / choir | (なし) |
| 揺れ物 (パッド・コード・リード共通) | flanger / phaser / chorus | chorus / flanger / phaser | 同左 | chorus / phaser | (なし) |
| リードのディレイ | 0.75 / 0.5 / 1.5 拍 | 同左 | 同左 | 同左 | 0.5 / 0.75 拍 (エコー) |
| ホールの大きさ | 0.78 / 0.85 / 0.92 | 同左 | 同左 | 同左 | (リバーブなし) |
| ビットクラッシュ | | | | | 6 / 7 / 8 bit |

ベースの音色はパターンとの相性で直す: アシッドのパターン (`bass_acid`、スライド付き) は必ず acid、acid は他のパターンでは使わない。
reese は長い音のパターン (`bass_sus` / `bass_dot4`) だけで、他はグロウルにする。長い音のパターンはベースの音量を 2 dB 下げる。

### パート別のチェーン

| パート | チェーン | 配置 |
|---|---|---|
| kick | `eq` (low +2 @ 80, mid -3 @ 350, hp 30) | 中央・ドライ。サイドチェインの検出元 |
| clap / snare | `eq` (hp 200) または `filter` (hp、ビルドで開く) → `reverb` (ルーム) | 中央。ビルドのロールでリバーブを深くする |
| hat / ohat | `eq` (hp 400〜500, high -2 @ 10 kHz) → `notepan` (hat のみ alternate 0.25)。ユーロビートのオープンは decay 0.25 (-20 dB まで約 110 ms ≒ 16 分 1 つ) で 0.2 | hat +0.15 / ohat -0.2 |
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
| lead2 | ジャンル別の音源 (上の表) → `eq` (hp 400, high -2) → `comp` → `delay` (0.5 拍) | +0.25 |
| keys | ジャンル別の音源 → `eq` → `chorus` → `comp` → `delay` → `reverb` (mix 0.3、ブレイクで 0.38) | -0.1 |
| vox | ジャンル別の音源 → `eq` → `chorus` → `comp` → `delay` → `reverb` (プレート風) | 中央 |
| rev_crash / rev_clap | `reverse: true` のクラッシュ (decay 3) / クラップ (decay 4) → `eq` (hp 300) → `width` | 小節頭でちょうど切れる |
| rev_kick | `reverse: true` のキック (decay 2.5、キットは曲と同じ) → `eq` (hp 40) | 中央 |
| uplift / downlift | `uplifter` / `downlifter` → `eq` (hp 200〜250) → (downlift は `delay` 1 拍) → `width` | |
| impact | `impact` → `eq` (hp 25, lp 8k) → `delay` (1 拍, mix 0.2) | ドロップ頭 |
| subdrop | `sub_drop` → `eq` (hp 25, lp 200) → `duck` (kick, 0.5) | ドロップ頭 |
| orch (eurobeat) | `euro_orch_hit` (follow: chord、`[1 5 8 10]`) → `eq` → `comp` → `delay` | ドロップ頭 |
| chip_sweep / chip_fall | `riser` / `fall` (`noise: lfsr`) → `eq` → `crush` | チップチューンだけ |
| master | `eq` (hp 25, mid -1 @ 300, mid2 +1 @ 3k) → `comp` (2:1, -10 dB) → リミッタ | |
| chiptune | lead / pulse2: `crush` (+ lead は `delay` のエコー)、arp: `crush` → `notepan`、tri: `eq` (hp 35) | Pulse1 -0.2 / Pulse2 +0.3。サイドチェイン・リバーブなし |

リバーブは 1 曲 5〜6 本 (clap・snare・riser・pad・lead・keys か vox)。変わり目の FX はリバーブを使わない (逆再生はそれ自体が膨らむ形、インパクト・リフターはディレイで尾を引かせる)。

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

### トランスのブレイク明けのキックのフェードイン

ブレイクの直後のビルドで、キックを「高域だけの薄い音」から少しずつ低域まで戻し、ドロップの頭で元の音にする
(`kick_fade_in`、`src/compose.rs`)。キックのトラックのオートメーションで書く:

| 型 (重み) | オートメーション (ビルドの頭 → 終わり、ビルドの長さに合わせる) | ドロップの頭 |
|---|---|---|
| ハイパス + 音量 (50%) | `fx.eq.hp` 400 → 30 Hz (指数)、`volume` 0.2 → 0.5 (直線) | `hold` で 30 Hz / 0.5 |
| ハイパスのみ (30%) | `fx.eq.hp` 400 → 30 Hz | 30 Hz |
| 従来どおり (20%) | (なし) | |

サイドチェインとの関係: `comp` (ベース・アルペジオ・リードなど) はキックのトラックのチェーン通過後 (volume の前) で
検出するので、ハイパスで低域が無い間は検出のピークが下がり、自然に浅くなる (キックの大きさと揃う)。`duck` (パッド・
サブ・pad2・サブドロップ) はキックのノート頭で決まった形に下げるので、そのままだと「キックが聞こえないのにパッドだけ深く
うねる」。そこで同じ区間で `fx.duck.depth` を元の深さの 35% → 100% に上げ、ドロップの頭で戻す。

関数はジャンルの設定 (`kick_fade_weights`) で有効にする形で、今はトランスだけ (ハウス・EDM は None)。25 曲のブレイク明けの
ビルド 32 回のうち 24 回でフェード (うち音量も 15 回)。seed 1 のキックだけの小節ごとの RMS: ビルド 1 小節目 -41.0 dB →
5 小節目 -24.1 dB → 7 小節目 -18.7 dB → ドロップ頭 -16.3 dB (テスト `trance_kick_fade`、曲全体の RMS -15.5 dBFS)。

### チップチューンの PWM

パルス波のデューティ比は `mods` の `dst: pw` で変調できる (LFO・env2・random・velocity)。変調は制御レート (0.67 ms) で
更新するので、幅を速く大きく動かす (env2 の短い decay・ノートごとの乱数) と、幅の跳びが波形の段差 (クリック) になる。
そこで `pw_steps` (デューティ比の段階) を足した: N なら変調後の値を 1/N 刻みに丸め、主オシレータの周期の頭 (立ち上がり) で
切り替える。幅で決まる直流の補正 (パルスの平均を 0 にする項) は 2 ms かけて均す。`pw_steps: 0` (既定) は従来と同じ計算。

| preset | 変調 | 使い方 (作曲) |
|---|---|---|
| `chip_pwm_lead` | duty 25%、lfo2 (2 拍周期の三角波) → pw 0.15 (10〜40%)、ディレイビブラート | リード (`chip_lead` と半々)。揺れの深さ (`mods.0.depth`) をセクションで変える: 最初の主題 A 0.05 / 副主題 B 0.12 / 山 0.18 |
| `chip_pwm_sweep` | duty 12.5%、env2 (decay 80 ms) → pw 0.375、`pw_steps: 8`: 50% → 37.5% → 25% → 12.5% | アルペジオ (`chip_pulse12` と半々) |
| `chip_duty_cycle` | duty 37.5%、random → pw 0.25、`pw_steps: 8`: ノートごとに 12.5〜62.5% | Pulse2 (ハーモニー / エコー、40%。他は `chip_square`) |

デューティの中心は従来どおりセクションで変える (A = 25%、B = 50%、A' = 12.5%、docs/genres.md 5.6)。
選択は別の乱数系列 (`chip-pwm`) なので、他の音色・メロディは変わらない。25 曲の使用数 (テスト `chip_pwm_usage`):
リード chip_pwm_lead 13 / chip_lead 12、アルペジオ chip_pwm_sweep 12 / chip_pulse12 13、Pulse2 chip_duty_cycle 8 / chip_square 17。

同じフレーズ (16 分の上下 + 長い音) の単体描画 (テスト `chip_pwm_presets`。NaN なし・ブロックサイズ 77 と一括で同じ PCM):

| preset | RMS (比べる既存) | 隣り合うサンプルの差の最大 (幅を変えない chip_square は 0.291) |
|---|---|---|
| `chip_pwm_lead` | -19.9 dB (chip_lead -19.7) | 0.291 |
| `chip_pwm_sweep` | -22.3 dB (chip_pulse12 -23.5) | 0.290 (段階なし `pw_steps: 0` だと 0.369) |
| `chip_duty_cycle` | -19.8 dB (chip_square -18.6) | 0.294 (段階なしだと 0.352) |

### キックのサイドチェインとポンピングの計測

`cargo test --release -- --ignored pump_report --nocapture` (`PUMP_SEEDS` で曲数): ドロップのキックの直後から 1/8 拍ごとに、
トラックのチェーンありとサイドチェインを外したもののレベル差 (dB) を平均する。

ベースの `comp` のリリースはテンポから決める: キックと同じ拍に音があるパターン (8 分・16 分・持続音) は 1 拍の 0.35 倍、
裏打ちだけのパターンは 0.25 倍で浅め (裏打ちはそもそもキックと重ならない)。ユーロビートのオクターブ系 (キックと重なる) は 0.3 倍で、裏打ちは他のジャンルと同じ浅い設定。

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

### ドラムキット (`kit`)

同じ `kind` でも、キットで合成パラメータ (キック: 終点の音程・ピッチの掃引量と時定数・減衰・クリック・歪み・胴の波形、
スネア: 胴の音程と量・ノイズの量と長さ・ノイズの HPF、クラップ: バンドパス・バーストの数と間隔・尾、ハット系: フィルタ・
金属音の割合と周波数・減衰、タム: 音程・ピッチの落ち方) をまとめて切り替える。作曲はジャンルごとに 1 つのキットを使う。

| kit | キック | スネア / クラップ | ハット | タム | 根拠 |
|---|---|---|---|---|---|
| `basic` | 48 Hz、掃引 ×4 / 30 ms、減衰 0.15 秒 | 185 Hz の胴 / 前打ち 3 (10 ms 間隔) + 主バースト | 金属音 40% | 110 Hz | 従来の音 (既定) |
| `house` | 52 Hz、掃引 ×3.5 / 22 ms、0.13 秒、クリック多め・歪み少なめ (丸く短い 909 風) | 200 Hz・ノイズ多め・HPF 2.2 kHz / 前打ち 4 (8 ms) + 主バースト | 金属音 20%・明るい (909 のハットはノイズ寄り) | 165 Hz・落ちが小さい (コンガ風) | genres.md 1.4・1.7、[Perfect Circuit][pc]: 909 のキックはピッチエンベロープの VCO + 短いクリックの経路 |
| `trance` | 44 Hz、掃引 ×5 / 35 ms、0.2 秒 (長めでサブ) | 長いテール (0.12 秒) / 0.16 秒の尾 | 少し長く明るい | 125 Hz | genres.md 2.4・2.7 |
| `bigroom` | 50 Hz、掃引 ×6 / 20 ms、0.24 秒、歪み 3.5 (音程の残る硬いキック)。作曲は曲の主音に tune を合わせる | 胴が太い / 前打ち 3 (12 ms) + 主バースト・0.2 秒の尾 (厚いレイヤー) | 暗め | 85 Hz・大きく落ちる (トライバル) | genres.md 3.4、[Splice][spl]: big room のキックは音程の付いた低域を伴う、[WA][wa] |
| `euro` | 58 Hz、掃引 ×5 / 12 ms、0.11 秒、クリック最大 (速く硬いアタック) | 230 Hz・短い / 前打ち 2 + 主バースト・短い (シンセドラム) | 金属音 60%・周波数 ×1.3 (ライド寄り) | 140 Hz・大きく落ちる (シンセタム) | genres.md 4.4・4.7 |
| `chip` | 4 bit の三角波、50 Hz、掃引 ×3 / 40 ms | 三角波の胴を少し + ノイズ / 前打ち 1 + 主バースト | 金属音なし (純ノイズ。`noise: lfsr` / `metal`) | 三角波 | genres.md 5.4・5.7、[NESdev][nes]: ノイズの短周期モード (93 / 31 ステップ) |

[pc]: https://perfectcircuit.com/signal/kick-drum-synthesis
[spl]: https://splice.com/blog/spinnin-records-big-room-house/
[wa]: https://blog.waproduction.com/how-to-create-a-big-room-kick-like-jaggs
[nes]: https://nesdev.org/wiki/APU_Noise

追加した種類: `rim` (ハウスのパーカッション)、`cowbell` (ハウス・ユーロビート)、`impact`・`sub_drop`・`uplifter`・`downlifter` (変わり目の FX)。
キットは basic の同じ種類と 1 発の RMS が ±5 dB 以内 (タムは ±7 dB)。big room のキックは長く歪むぶん gain を 0.45 に下げた (曲全体で RMS が -14 dBFS を超えないように)。

### 打楽器の拍からの位置 (クラップの遅れの補正)

EDM のクラップが拍より遅く聞こえる、という指摘を受けて、1 発ずつ描画して拍からの位置を測った (`render::tests::hit_timing`。
140 BPM・2 拍目に 1 発、マスターは既定)。指標 (どれも拍の 80 ms 前から 150 ms 後までで探す):

- **主アタック**: 5 ms 窓 (中心) の RMS が、その最大の -3 dB に最初に達する位置。聞こえるアタック (最も大きいバーストの頭) の目安
- **立ち上がり**: 1 ms 窓の RMS が、その最大の -20 dB を最初に超える位置 (最初に音が出る位置)
- **エネルギー 50%**: 上の区間のエネルギーの累積が半分に達する位置 (重心。余韻が長いほど遅い)

従来のクラップは「間隔 gap のバーストを cwin まで並べ、cwin から余韻」で、余韻の頭 (最も大きい部分) が cwin (10〜60 ms) 遅れていた。
big room は 5 連 (60 ms) の後に音量 0.8 の長い余韻が来るので、主アタックが 61 ms 遅れていた。
直し方: バーストを「前打ち (0.7) を拍の前に並べ、主バースト (1.0、3 ms で減衰) + 余韻を拍の上に」とし、レンダラがクラップの
ノートオンを前打ちの長さ (`DrumParams::preroll`) だけ早める (譜面上は拍の上のまま。曲頭より前には出さず、その分の前打ちを
飛ばす。duck などのトリガーは早めない元のノート頭を使う)。big room の前打ちは 5 連 (60 ms) だと拍の前に長く出すぎるので 3 つ
(36 ms) にした。スネアは胴とノイズが 0 ms から鳴るので変えていない。

| kit | 音 | 主アタック (ms) | 立ち上がり (ms) | エネルギー 50% (ms) | 補正前 (主アタック / 立ち上がり / 50%) |
|---|---|---|---|---|---|
| basic | kick | 0.4 | -0.3 | 51.6 | (変更なし) |
| basic | clap | -0.9 | -30.4 | 27.8 | 18.4 / -0.4 / 54.7 |
| basic | snare | 0.1 | -0.4 | 22.1 | 0.1 / -0.4 / 22.1 |
| house | kick | 0.4 | -0.3 | 45.3 | (変更なし) |
| house | clap | -0.5 | -32.4 | 29.7 | 9.7 / -0.4 / 55.3 |
| house | snare | -0.0 | -0.4 | 20.8 | -0.0 / -0.4 / 20.8 |
| trance | kick | 0.3 | -0.4 | 58.3 | (変更なし) |
| trance | clap | -0.2 | -33.4 | 37.4 | 21.6 / -0.4 / 65.5 |
| trance | snare | 0.1 | -0.4 | 30.7 | 0.1 / -0.4 / 30.7 |
| bigroom | kick | -0.2 | -0.5 | 69.4 | (変更なし) |
| bigroom | clap | 0.4 | -36.4 | 43.1 | 60.8 / -0.4 / 85.2 |
| bigroom | snare | 0.0 | -0.4 | 33.5 | 0.0 / -0.4 / 33.5 |
| euro | kick | -0.0 | -0.4 | 48.2 | (変更なし) |
| euro | clap | -1.1 | -12.4 | 18.3 | 0.5 / -0.4 / 30.0 |
| euro | snare | -0.1 | -0.4 | 17.2 | -0.1 / -0.4 / 17.2 |
| chip | kick | 0.6 | -0.2 | 48.2 | (変更なし) |
| chip | clap | -0.4 | -10.4 | 17.2 | 9.7 / -0.5 / 27.1 |
| chip | snare | 0.2 | -0.5 | 20.2 | 0.2 / -0.5 / 20.2 |

補正後はクラップ・スネアの主アタックが全キットで拍から ±1.1 ms、キックとの差 ±1.5 ms (テスト `hits_on_the_beat`: ±3 ms、
ブロックサイズ 77 でも同じ値)。キット (basic を含む) のクラップは全部 10 ms 以上遅れていた (basic 18 ms・trance 22 ms) ので、
kit を書かない譜面のクラップも変わる (手書きの examples・`tests/fixtures/` のクラップの音の位置が変わる。テストは通る)。

サイドチェイン: クラップのトラックは `eq` → `reverb` (predelay 12 ms はウェットだけ) で、キックを検出元にする `comp` / `duck` は
掛けていない。マスターのグルーコンプ (attack 10 ms、ratio 2、自己検出) はクラップ・キックに共通で、前後関係は変わらない。

### ジャンル間の音色の使い回し (計測)

`cargo test --release -- --ignored timbre_report --nocapture`: 各ジャンル 8 曲の同じパートを、決まったフレーズでソロ描画
(サイドチェインは外す) して特徴量 (5 帯域のエネルギー比・スペクトル重心の近似・最初の発音が -20 dB に落ちるまでの時間) を測り、
ジャンルの平均どうしの距離 (帯域差の RMS / 6 + 重心の差 (オクターブ) + 減衰時間の比の log2) を出す。
「共有」は全く同じ音源 (プリセット・全パラメータ) を使う曲が両方のジャンルにある組の数 (10 組中)。

| パート | 改善前: 共有 (/10) | 改善前: 距離 平均 / 最小 | 改善後: 共有 | 改善後: 距離 平均 / 最小 (組) |
|---|---|---|---|---|
| kick | 3 | 0.69 / 0.00 | 0 | 1.65 / 0.60 (house-euro) |
| clap | 3 | 0.00 / 0.00 | 0 | 0.77 / 0.42 (trance-EDM) |
| snare | 6 | 0.39 / 0.00 | 0 | 1.87 / 0.82 (house-euro) |
| hat | 6 | 0.56 / 0.00 | 0 | 1.52 / 0.68 (trance-EDM) |
| ohat | 6 | 0.00 / 0.00 | 0 | 1.28 / 0.62 (trance-EDM) |
| perc | 1 | 8.44 / - | 0 | 7.92 / 1.92 (trance-EDM) |
| crash | 6 | 0.42 / 0.00 | 0 | 1.55 / 0.55 (trance-EDM) |
| bass | 6 | 1.14 / 0.16 | 0 | 0.97 / 0.34 (house-EDM) |
| chords | 0 | 1.81 / 0.54 | 0 | 1.86 / 0.76 (trance-euro) |
| pad | 6 | 0.73 / 0.25 | 0 | 0.70 / 0.30 (trance-euro) |
| arp | 1 | 1.94 / 1.32 | 0 | 3.27 / 1.72 (euro-chip) |
| lead | 3 | 0.93 / 0.26 | 0 | 1.05 / 0.28 (trance-euro) → euro_hyper_saw の追加後 1.03 / 0.33 (trance-euro) |
| lead2 | 6 (4 ジャンル全部が同じ) | 0.00 / 0.00 | 0 | 3.60 / 0.49 (EDM-euro) |
| keys | 3 (3 ジャンル全部が同じ) | 0.00 / 0.00 | 0 | 2.24 / 1.30 (trance-euro) |
| vox | 6 (4 ジャンル全部が同じ) | 0.00 / 0.00 | 0 | 1.31 / 0.62 (trance-euro) |
| 計 | 47 (lead2 / keys / vox を含めると 62) | 1.42 | 0 | 2.03 (15 パートで 2.14) |

lead2 / keys / vox は改善前、使うジャンル全部で全く同じ音源 (パルス + ビブラート / fm_epiano / パルス + ビブラート) だった
(音量だけ vox のダンス系 0.12 とユーロビート 0.17 で違う)。改善後はジャンルごとに別の音源で、音量は音色を変えていない
ジャンル (keys: トランス、lead2: EDM、vox: ユーロビートからダンス系の -3 dB を引いた値) と同じフレーズで ±6 dB 以内
(テスト `melody_parts_per_genre`。RMS: keys トランス -18.7 / EDM -20.4 / ユーロビート -19.2 dB、lead2 ハウス -32.3 / トランス -33.9 /
EDM -31.2 / ユーロビート -32.7 dB、vox ハウス -25.9 / トランス -26.0 / EDM -26.6 / ユーロビート -21.4 dB)。
vox の EDM は最初 PWM パッドにしたが、ユーロビートの矩形波と距離 0.21 と近かったので FM のガラス (glass_pad) にした (0.62 以上)。

ベース・パッドの平均距離はほぼ変わらない (同じ役割の音は帯域の形が似る) が、同一音源の共有は無くなった。
パッドの最小 (trance-euro 0.30) とリードの最小 (0.28) は、どちらも supersaw 系・ストリングス系で近い。

ドラムは改善前、ダンスジャンルどうしでクラップ・オープンハットなどが全く同じ音 (距離 0.00) だった。改善後はどのパートも同一音源の共有が無い
(ベースのアシッドはハウスとトランスでパラメータを変えた)。

### 変わり目の FX (`src/compose/transition.rs`)

`fx_at(b, Fx::X, bar, beats)` が「`bar` 小節の頭に向けて FX を置く」汎用の関数 (lead-in 系 = リバースシンバル・リバースキック・
リバースクラップ・アップリフターは `beats` 拍かけて膨らみ `bar` の頭でちょうど切れる。他は `bar` の頭から鳴る)。
ジャンルに無い FX (チップチューンでのリバースシンバルなど) は何もしないので、転調の前兆など他の箇所からも呼べる。
セクション境界への配置 (`transitions`) は、境界の重要度とジャンル・シードで種類と有無を変える:

| 境界 | 置くもの (確率はジャンル別) |
|---|---|
| ドロップ (サビ) の頭 (重要度 3) | 直前にリバースシンバル (house 70% / trance・euro 85% / EDM 60%、長さ 2〜8 拍)、そうでなければリバースクラップ 2 拍。ビルドの最後の 1 拍 (キックが止まる) にリバースキック (EDM 55% / house 35% / trance 25%)。trance・EDM は 40% でビルドの最後の 4 小節にアップリフター。頭にインパクト (EDM 85% / trance 60% / euro 40% / house 25%) とサブドロップ (EDM 80% / trance 50%)。ユーロビートは 70% でオーケストラヒット |
| ブレイクの入り (重要度 2) | house・euro はダウンリフター (60%)、他は時々インパクト (trance・EDM は既存の fall がある) |
| ブレイク明け (重要度 2) | リバースキック / リバースクラップ / 短いリバースシンバルのどれか |
| その他のセクション頭 (重要度 1) | 40% で短いリバースシンバル (2 拍)。アウトロの頭は 50% でダウンリフター |
| ドロップ内の 8 小節フレーズの頭 (重要度 0) | 30% で短いリバースシンバル、20% でリバースクラップ (ユーロビート以外) |
| 転調する小節 (予兆) | 頭に向けて 1 小節のリバースシンバル (チップは LFSR ノイズのスイープ)。境界の FX が既にあるとき・キメの直後は置かない。和音の予兆 (`harmony::foreshadow`) とライザーに重ねる |
| チップチューン | 現代的な FX は使わず、山の主題の前に LFSR ノイズのスイープ (70%)、ブリッジの頭に下降ノイズ (60%) |
| ウインドチャイム (別の乱数系列) | ブレイクの頭から 2 小節の下降、落ちサビ・ブリッジの頭に向けて 1 小節の上昇 (確率は下の「楽器系の音源」) |

キメ (ユーロビートの転調前の全休止) の直後には吸い込み系を置かない。全て 4 小節グリッド上の小節頭に置き、clip 名を `fx_` で
始める (4 小節グリッドの検査では飾りとして扱う)。25 曲 × ジャンルの配置数 (テスト `transition_fx_variety`):

| ジャンル | rev_crash | rev_clap | rev_kick | uplift | impact | subdrop | downlift | orch | chip_sweep | chip_fall |
|---|---|---|---|---|---|---|---|---|---|---|
| house | 67 | 30 | 23 | | 16 | | 27 | | | |
| trance | 94 | 25 | 17 | 17 | 43 | 23 | 14 | | | |
| edm | 79 | 31 | 40 | 16 | 53 | 45 | 17 | | | |
| eurobeat | 123 | 9 | | | 45 | | 13 | 65 | | |
| chiptune | | | | | | | | | 57 | 18 |

配置の内訳 (セクション × 種類) は `cargo test --release -- transition_fx_variety --nocapture` で出る。

### ベースのリズムパターン (`src/compose/rhythm.rs`)

1 小節・16 分グリッドのパターン (`follow: root`)。`x` = 発音、`8` = オクターブ上、`5` = 5 度、`g` = ゴーストノート (弱い音)。

| 名前 | リズム (16 分) | 音高 | キックと重なる | 主に |
|---|---|---|---|---|
| `bass_off` | `..1...1...1...1.` | ルート | × | 全ダンス (ヴァース) |
| `bass_roll` | `.111.111.111.111` (2・3 発目を弱く) | ルート | × | トランス |
| `bass_roll16` | `1111111111111111` | ルート | ○ | トランス |
| `bass_gallop16` | `..11..11..11..11` | ルート | × | トランス |
| `bass_pump` | `1.1.1.1.` (8 分、表にアクセント) | ルート | ○ | ハウス・ビルド・ユーロビートの A メロ |
| `bass_house` | `1..1..b7.1...5..` | ルート・♭7・5 | ○ | ハウス |
| `bass_tresillo` | `1..1..8.1..1..5.` (3+3+2 × 2) | ルート・オクターブ・5 | ○ | ハウス |
| `bass_funk` | `1..g..8..g1.7.5.` (休符とゴースト) | ルート・オクターブ・7・5 | ○ | ハウス |
| `bass_acid` | 16 分 + アクセント (@120) + スライド (`~`) | ルート・オクターブ・7・5・10 | ○ | ハウス・トランス (acid の音色と組) |
| `bass_electro` | `1.81.8..1..8.1..` | ルート・オクターブ | ○ | EDM |
| `bass_dot8` | `1..1..1..1..1.8.` (3+3+3+3+2+2) | ルート・オクターブ | ○ | EDM |
| `bass_dot4` | 付点 4 分 × 2 + 4 分 (長い音) | ルート | ○ | EDM (reese・グロウル) |
| `bass_sus` | 全音符 | ルート | ○ | EDM (big room の長い sub) |
| `bass_oct` | `1.8.1.8.1.8.1.8.` | ルート・オクターブ | ○ | ユーロビート・チップ |
| `bass_oct16` | `1818181818181818` | ルート・オクターブ | ○ | ユーロビート |
| `bass_gallop` | `1.88 1.88 1.88 1.88` | ルート・オクターブ | ○ | ユーロビート |
| `tri_arp` | `1.5.8.5.1.5.8.5.` | アルペジオ | ○ | チップ |
| `tri_root5` | `1.5,.1.5,.…` (8 分) | ルート + 下の 5 度 | ○ | チップ |
| `tri_walk` | 4 分で 1-3-5-6 | ウォーキング | ○ | チップ |

セクションごとの選び方: ドロップ (サビ・主題) は曲の主パターン、2 回目以降のドロップは 35% で密なパターン (ハウス: pump、
トランス: roll16、EDM: electro、ユーロビート: oct16、チップ: oct)、ヴァース・A メロ・副主題は疎なパターン (下表) から、
ビルドは 35% で 8 分のルート連打 (`bass_pump`) で押す。ブレイクはベースを抜く (従来どおり)。

| ジャンル | 主パターンの候補 | 疎なパターンの候補 |
|---|---|---|
| house | house / off / tresillo / funk / pump / acid | off / tresillo / funk |
| trance | roll ×2 / off / roll16 / gallop16 / acid | off / gallop16 |
| edm | off / electro / sus / dot8 / dot4 | off / dot8 / dot4 |
| eurobeat | off ×6 / oct / gallop / oct16 (裏打ちが 2/3) | off ×2 / pump |
| chiptune | oct / tri_arp / tri_root5 / tri_walk | tri_arp / tri_walk / tri_root5 |

**アプローチノート**: ヴァース・ドロップでは確率 (house 60% / trance 40% / EDM 35% / euro 70% / chip 50%) で、4 小節ブロックの
最後の小節 (セクション最後のブロックを除く) を「最後の 8 分を空けた版」(`<名前>_f` = 3 小節 + 空けた 1 小節の 4 小節 clip) にし、
空けた 8 分に次の小節のコードのルートの 1 音下 (スケール上) の音を置く (`fill_bass_appr`、follow: none、transpose で次のルートへ)。
次のルートが同じ・臨時記号付きのコード・転調の直前は 5 度で跳ねる (`fill_bass_pop`)。

**サイドチェイン**: パターンの `on_kick` (キックと同じ拍に音があるか) で、ベースの `comp` のリリースと深さを変える
(重なる: 1 拍の 0.35 倍で深く、裏だけ: 0.25 倍で浅く)。サブベースを分けた曲では、裏だけのパターン (4 小節版も) をサブでは
持続音 (`bass_sus`) にする。

ジャンル別の分布 (25 曲 × ジャンル、ベースが鳴る小節数の割合。テスト `bass_pattern_distribution`):

| ジャンル | 分布 (上位から) | アプローチノート (25 曲) |
|---|---|---|
| house | off 28%, funk 20%, tresillo 19%, pump 15%, house 11%, acid 5%, (hit / sus 各 1%) | 132 回 |
| trance | roll16 23%, gallop16 22%, off 21%, roll 19%, acid 11%, pump 2% | 56 回 |
| edm | off 33%, electro 32%, dot8 18%, dot4 8%, sus 5%, pump 3% | 69 回 |
| eurobeat | off 55%, gallop 13%, oct16 13%, pump 10%, oct 7% (裏打ちにする前: oct 39%, oct16 26%, gallop 16%, pump 10%, off 7%) | 212 回 |
| chiptune | tri_walk 25%, tri_root5 23%, tri_arp 22%, oct 19%, tri_half 10% | 174 回 |

ジャンル間の分布の全変動距離は 0.68 (house-EDM) 〜 0.99 (チップと他)。ユーロビートを裏打ち主体にした後は house-euro 0.59 が最小 (他は 0.64 以上)。改善前は 1 曲 1 パターン (ブレイク以外の全セクションで同じ) で、
ジャンルごとの候補は 2〜4 種類だった。

### 楽器系の音源 (鍵盤・ストリングス・ギター・ウインドチャイム)

サンプル素材は使わず、既存のシンセの組み合わせ (プリセット) で作った「それっぽい」音。足した機能は 3 つだけ:
`mods` の `dst: decay` (音量エンベロープの decay の長さ。`keytrack` と組んで低音ほど長く)、`noise_decay`
(ノイズを発音ごとに減衰させる。ハンマー・ピック・弓の打撃音)、ドラムの `kind: wind_chime` (1 回のトリガーで多数の粒)。

| preset | 作り方 | ねらい |
|---|---|---|
| `rhodes` | FM 比 14、変調指数 0 + env2 (180 ms) 0.8 + ベロシティ 0.5 − keytrack 0.3、1 oct 上のサイン 12%、keytrack → decay −0.4 | DX7 の E.PIANO の「トーンバーの鐘」(13・15 倍音) が頭だけ鳴る。サインの胴が残る。fm_epiano (比 1 の調和的な倍音) と違う |
| `wurli` | FM 比 1、指数 1.1 + env2 (300 ms) 1.2 + ベロシティ 0.8、同じ高さの矩形波 10%、ローパス 3.8 kHz | リード的な鳴り。作曲では使っていない (チェーンで drive + tremolo を足す前提の素材) |
| `grand_piano` / `soft_piano` | saw × 3 (× 2) を ±3 (2.5) セント、+12.06 半音のサイン 22% (伸びた倍音のうなり)、ノイズ 0.3 (0.12) を 25 ms で減衰 (ハンマー)、ローパス 1.1 kHz (700 Hz) + フィルタエンベロープ +2.8 (+2.2) oct を 0.5 秒 (0.7 秒) で閉じる (高次倍音が速く減衰)、keytrack → カットオフ 0.9、ベロシティ → カットオフ 1.0 (1.2)、keytrack → decay −0.6 | 打撃の頭・明るい高音・長い低音。押さえたままで -20 dB に落ちるまで A1 3.37 秒 / A3 1.89 秒 / A5 0.88 秒 |
| `string_stac` | saw × 4、A 4 ms・D 140 ms・S 0、弓の擦れ (ノイズ 0.05 を 40 ms) | ユーロビート・ハウスの刻み |
| `string_legato` | saw × 5、A 120 ms、ローパス 3.8 kHz、ビブラート 5.2 Hz ±0.15 半音を 0.45 秒かけて (lfo1 の `delay`) | string_pad (A 350 ms・3.2 kHz・±0.08) より速く明るく、揺れが深い |
| `string_pizz` | KS (ダンピング 0.45)、D 450 ms・S 0、ローパス 3 kHz | 短い撥弦 |
| `string_trem` | saw × 4 の持続音、lfo2 (12.5 Hz 三角波) → amp 0.45 | ブレイクの緊張 |
| `gtr_power` / `gtr_mute` / `gtr_lead` / `gtr_clean` | KS (ダンピング 0.2 / 0.6 / 0.15 / 0.35) + ピックのノイズ (15 / 8 / 10 / 6 ms)、ローパス 4.5 / 1.8 / 4 / 6 kHz。mute は 1 oct 下のサイン 0.35 (胴鳴り) で D 180 ms、lead はモノ・glide 50 ms・ディレイビブラート | 歪み・キャビネットはチェーン: `eq` hp 90 → `drive` 5〜8 → `eq` (hp 110、lp 4.5〜5.5 kHz、+4 dB @ 1.6 kHz、−3 dB @ 400 Hz)。歪みの前のローパス (プリセット) と後のローパス (eq) で、折り返しと KS のレベルの暴れを抑える (drive は出力を正規化) |

ウインドチャイム (`kind: wind_chime`): 両端自由の棒の振動モード (1 : 2.756 : 5.404、相対音量 1 / 0.5 / 0.25、高いモードほど
短く鳴る) を、減衰する回転 (coupled form、1 モード 6 回の乗算) で作る。一番低い棒 1.6 kHz から `range` 半音上まで `grains` 本を、
ノートの音長のあいだに `dir` の順に鳴らす (最初の粒が音長の頭、最後の粒が音長の終わり。間の粒は `jitter` で時刻・音程・強さ・パン
をずらす)。乱数はトラックのシードと発音の通し番号から引くので、ブロックサイズに依らず決定的。棒の低い順に左 (−0.7) から右 (+0.7) へ
振る。`reverse: true` ではステレオのまま音長ぶんを合成して後ろから読む。ナイキストの 0.42 倍を超えるモードは鳴らさない。

#### 単体の計測 (`cargo test --release -- --ignored instrument_report --nocapture`)

フレーズ `1:8 3 5 8 5 3 1:4 | [1 3 5]:1` (A3 マイナー、145 BPM、volume 0.25) を単体で描画。重心はスペクトル重心の近似 (5 帯域の中心の
エネルギー重み付き幾何平均)、-20 dB は C4 の全音符 1 つがピークから -20 dB に落ちるまで (全音符の長さ 1.65 秒で打ち切り)、
描画は比べる既存の音との CPU 時間の比 (マシンの負荷で ±20% 程度揺れる)。

| preset | RMS (比べる既存) | 帯域 <120 / 500 / 2k / 8k / > (dB) | 重心 | -20 dB | 描画の比 |
|---|---|---|---|---|---|
| `rhodes` | -20.0 (fm_epiano -21.2) | -26 / -2 / -8 / -10 / -19 | 455 Hz | 1.71 秒 | 1.03 |
| `wurli` | -22.3 (fm_epiano -21.2) | -34 / -6 / -1 / -15 / -39 | 759 Hz | 1.69 秒 | 1.13 |
| `grand_piano` | -24.1 (house_piano -22.0) | -26 / -3 / -3 / -12 / -25 | 581 Hz | 1.67 秒 | 0.99 |
| `soft_piano` | -23.8 (fm_epiano -21.2) | -26 / -3 / -4 / -13 / -30 | 516 Hz | 1.69 秒 | 0.83 |
| `string_stac` | -35.8 (stab -31.4) | -26 / -4 / -3 / -11 / -25 | 612 Hz | 0.09 秒 | 0.92 |
| `string_legato` | -20.9 (string_pad -21.5) | -27 / -2 / -4 / -12 / -29 | 490 Hz | 1.63 秒 | 0.88 |
| `string_pizz` | -39.4 (pluck -33.6) | -11 / -8 / -4 / -4 / -18 | 1141 Hz | 0.23 秒 | 0.72 |
| `string_trem` | -21.2 (string_pad -21.5) | -27 / -2 / -4 / -13 / -30 | 488 Hz | 1.47 秒 | 0.72 |
| `gtr_power` | -30.7 (ks_pluck -29.0) | -15 / -6 / -3 / -6 / -19 | 977 Hz | 1.68 秒 | 0.90 |
| `gtr_mute` | -38.2 (pluck -33.6) | -7 / -2 / -9 / -13 / -29 | 261 Hz | 0.11 秒 | 0.89 |
| `gtr_lead` | -33.3 (ks_pluck -29.0) | -12 / -9 / -3 / -5 / -19 | 1141 Hz | 1.68 秒 | 0.53 |
| `gtr_clean` | -34.6 (ks_pluck -29.0) | -11 / -11 / -4 / -4 / -14 | 1376 Hz | 0.50 秒 | 0.96 |

テスト `instrument_presets_sane`: どのプリセットも NaN/Inf なし・ピーク 0.88 以下・同じ役割の既存の音と ±6 dB・ブロックサイズ 77 と
一括で同じ PCM・音域の両端 (2 オクターブ下の和音と 2〜3 オクターブ上の 16 分) で有限・無音でない・ピーク 0.95 以下。
ウインドチャイムは 4 通り (既定 / 下降 20 粒 jitter 0.8 / 順不同 tune 7 decay 2 / 逆再生) で RMS -30.0〜-32.6 dB (crash 1 発 -31.4)、
ピーク 0.19〜0.23、左右の相関 0.86〜0.89 (粒ごとのパンで広がる。チェーンの `width` でさらに広げる)。

#### 作曲での割り当て (`sound::instruments`、`transition::chimes`)

編曲 (メロディの配置) が済んでから、別の乱数系列 ("instruments" / "chime") で選ぶ。他の音色・メロディ・配置は変わらない。
既存のパートの配置をセクションの種類で写す (`copy_notes`) か、既存のトラックの音源を差し替えるだけで、配置の規則は増やしていない。
チップチューンは使わない (チップ音源の統一感)。

| ジャンル | 割り当て (確率) | トラック |
|---|---|---|
| house | コード (スタブ / M1 ピアノ) をグランドピアノ風に (45%)、ヴァースのコードを Rhodes に移す (45%、トレモロ + フェイザー)、ドロップにストリングスのスタッカートをコードと同じリズムで 1 オクターブ上に (30%) | `chords`、`ep`、`str` |
| trance | ブレイクの主題の鍵盤を soft_piano に (45%)、ロングトーン (vox) を string_legato に (50%)、ヴァースのアルペジオをピチカートに移す (35%)、ブレイクのパッドに 1 オクターブ上の string_trem (35%) | `keys`、`vox`、`pizz`、`str` |
| EDM | ブレイクの主題の鍵盤をグランドピアノ風に (40%)、ドロップのコードに歪んだパワーコード (`[1 5 8]`、コードと同じリズム) を重ねる (30%) | `keys`、`gtr` |
| euro-beat | ギター (55%): A / B メロはパームミュートの 8 分刻み (`[1 5]`)、サビはブラスと同じリズムのパワーコード。リフのリードを歪んだギターで 1 オクターブ下に (40%)。サビの裏にストリングスのスタッカート (8 分、上の声部、40%)。落ちサビの鍵盤をグランドピアノ風にして、B メロの前半に 8 分のピアノの刻み (40%) | `gtr`、`gtr2`、`gtr_lead`、`str`、`keys`、`pno` |
| 変わり目 (chiptune 以外) | ブレイクの頭から 2 小節の下降 (trance 50% / house 35% / euro 30% / EDM 20%)、落ちサビの頭に向けて 1 小節の上昇 (trance 60% / euro 50% / house 45% / EDM 30%)、ブリッジの頭に向けて上昇 (25%)。キメの直後は上昇を置かない | `chime_down`、`chime_up` |

チェーンにリバーブは足していない (1 曲のリバーブの本数を増やさない)。差し替えた keys / vox は元のチェーン (ホール) のまま。
ジャンル間で同じ音源を共有しない (同じプリセットでも ADSR・カットオフ・ダンピング・棒の数などをジャンルで変える)。

#### 使用数と音量 (`cargo test --release -- --ignored instrument_usage_and_levels --nocapture`)

25 曲 × ジャンル。音量は、曲の中でそのトラックだけを鳴らし (他トラックを参照するサイドチェインは外す)、ノートのある小節
(小節頭に向けて鳴らす clip は前の小節から) の RMS。比べる既存は、新しいトラックは同じ曲の同じ役割のトラック、差し替えは差し替えて
いない曲の同じトラック。どれも ±6 dB 以内、新しい音源 19 種でジャンル間の共有 0。

| ジャンル | 音源 | 使用 (/25) | RMS (dB) | 比べる既存 (dB) |
|---|---|---|---|---|
| house | ep (Rhodes) | 8 | -24.6 | chords -27.7 |
| house | chords = grand_piano | 8 | -23.0 | chords -27.8 |
| house | str = string_stac | 6 | -28.3 | chords -23.6 |
| house | chime_up / chime_down | 5 / 7 | -29.8 / -32.6 | crash -30.3 |
| trance | keys = soft_piano | 11 | -23.2 | keys -20.7 |
| trance | vox = string_legato | 12 | -26.2 | vox -26.8 |
| trance | pizz | 6 | -34.1 | arp -34.4 |
| trance | str = string_trem | 10 | -25.8 | pad -22.6 |
| trance | chime_up / chime_down | 1 / 11 | -27.1 / -29.7 | crash -29.4 / -30.1 |
| EDM | keys = grand_piano | 10 | -23.6 | keys -22.0 |
| EDM | gtr (パワーコード) | 7 | -29.6 | chords -31.6 |
| EDM | chime_up / chime_down | 3 / 6 | -29.6 / -32.7 | crash -29.4 |
| euro-beat | gtr (ミュート) / gtr2 (パワーコード) | 11 / 11 | -33.7 / -32.4 | chords -31.5 |
| euro-beat | gtr_lead | 8 | -30.1 | lead -26.0 |
| euro-beat | str = string_stac | 9 | -33.8 | chords -31.7 |
| euro-beat | pno / keys = grand_piano | 10 / 2 | -31.0 / -21.9 | chords -31.6 / keys -19.3 |
| euro-beat | chime_up | 6 | -31.6 | crash -35.4 |

euro-beat の keys は落ちサビのある曲にしか無い (25 曲中 9 曲) ので、グランドピアノ風は 2 曲。B メロの刻み (`pno`) で 10 曲に出る。
