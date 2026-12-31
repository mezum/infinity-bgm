# 音作りの早見表 (作曲担当向け)

> ジャンルの名前の付け直し (2026-12-14): edm → `bigroom` (Big Room)、house → `pianohouse` (Piano House)、techno → `peaktime` (Peak Time Techno)、trance → `uplifting` (Uplifting Trance)、dubstep → `melodicdubstep` (Melodic Dubstep)、hardstyle → `euphoric` (Euphoric Hardstyle)。旧名の別名は無い。日付つきの調査・記録の本文は書いた時点の旧名のまま (テスト名・ファイル名・コマンド例は新しい名前に直した)。

音色プリセットとエフェクトチェーンの組み合わせ例。プロパティの意味と既定値は [score_format.md](score_format.md) の「音源」「エフェクトチェーン」を参照。数値は出発点で、曲ごとに調整する。チェーンは **上から順に信号が流れる**。

作曲アルゴリズム (`crates/compose-std/src/compose/sound.rs`) が実際に使っている組み合わせは、後半の「作曲が使う音色とチェーン」にまとめた。

全体の方針:

- 低域を持つのはキック・ベースだけにして、それ以外は `eq` の `hp` で 100〜300 Hz 以下を切る (濁り防止。負荷もほぼ無い)
- キックとぶつかるパート (ベース・パッド・コード・リード) にはサイドチェインを掛ける。拍で形を決めたいなら `duck`、自然に追従させたいなら `comp` の `source: kick`
- 空間系 (`delay` → `reverb`) はチェーンの最後。リバーブには `lowcut` (200〜400 Hz) を入れて低域を濁らせない
- リバーブはトラックごとに負荷が掛かるので、1 曲で 4〜6 本までを目安にする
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
| ユーロビートの厚いリード (既定、リフとサビ) | `preset: euro_thick_lead` (下の「ユーロビートのリード」)、ベロシティ → カットオフ | `drive` (2.0, mix 0.3) → `eq` (hp 150, mid2 +2 @ 3 kHz) → 揺れ物 (0.35) → `comp` (source kick, 3 dB) → `delay` → `reverb` (mix 0.12, predelay 10)。音量 0.17 |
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

`eq` (hp 25, mid -1 @ 300 Hz。カットだけでブーストしない。「高域の戻し」) → `comp` (threshold -10, ratio 2, attack 10, release 200) → (必須の帯域制限 20 Hz〜20 kHz → リミッタ)。DJ 風の遷移には `filter` を最後に置いて `fx.filter.cutoff` をオートメーションする。

## リバーブの使い分け (種類の代わりにパラメータで)

| 雰囲気 | size | damp | predelay | lowcut / highcut |
|---|---|---|---|---|
| ルーム (スネアの響き) | 0.3〜0.5 | 0.5〜0.7 | 5〜15 ms | 300 / 8000 |
| ホール (パッド・リード) | 0.8〜0.95 | 0.3〜0.5 | 20〜40 ms | 200 / 7000 |
| プレート風 (ボーカル的なリード) | 0.6〜0.75 | 0.1〜0.2 (明るく) | 0〜10 ms | 300 / 0 |

## ジャンル別の傾向

- **trance**: supersaw リード + パッドに長いリバーブ、全パートにサイドチェイン (comp でも duck でも)。アルペジオにピンポンディレイ
- **house**: スタブ / M1 ピアノ / オルガンのコード + オルガンベース / FM ベース。ハット・シェイカーに 16 分のスウィング (54〜58 %)、ハットは少し暗く。フランジャーやフェイザーを薄く、ハットに notepan。リバーブは短め (下の「ジャンル別の音源の現状と調整」)
- **deep house**: m9 / maj9 のオルガン寄りのスタブを付点 8 分のディレイで、暗いパッド (LP 400 Hz・16 拍の LFO)、エレピ (トレモロ) のリード、サブ寄りのベース (時々テックハウスのローリングベース)。ハット・シェイカー・パーカッション・ベース・スタブに 59〜61 % のスウィング。キックは丸くクリックが弱い。リバーブは短め (下の「ディープハウス」)
- **dubstep** (メロディック寄り): ハーフタイムのドラム (キック 1 拍目 + 裏、太いスネア 3 拍目)、ウォブルベース (テンポ同期のフィルタの LFO を 1/4・1/8・1/8T・1/16 で切り替え) + サイン波のサブ、歌う saw のリード、まばらな鍵盤のコード、柔らかく広いパッド。中高域を刺さらせない (ウォブル・リード・鍵盤の 5〜6 kHz 以上を削る) (下の「ダブステップ」)
- **EDM**: reese / FM ベースに drive、ドロップのリードは supersaw + 強めのサイドチェイン (ratio 8〜10)
- **eurobeat**: 16 分のシンセリフとサビを厚いリード (`euro_thick_lead`、時々歪ませた supersaw `euro_hyper_saw`) で、ブラス系のコード、ベースは裏打ち (時々 8 分 / 16 分のオクターブ・ギャロップ)、ハットは C C O - (16 分でクローズ 2 つ・短いオープン・休み)。リバーブは控えめ
- **chiptune**: `chip_square` / `chip_lead` + `crush`、ドラムは `noise: lfsr`。リバーブは使わず、短いディレイと notepan / autopan で広げる。ビブラートは `lfo1` + `delay` (ディレイビブラート)、ピッチスライドは `env2` → pitch

---

## 作曲が使う音色とチェーン (`crates/compose-std/src/compose/sound.rs`)

`generate` が書き出す譜面の音作り。音色は `preset` を土台にして、ADSR (常に書き出す) と主要な上書き (フィルタ、ユニゾン、`mods`) を書く。曲ごとの選択は、メロディとは別の乱数系列で決める (同じシードならメロディは音作りの変更の影響を受けない)。

### 曲ごとに変わるもの

| 項目 | house | trance | edm | eurobeat | chiptune |
|---|---|---|---|---|---|
| ドラムキット (`kit`) | `house` (909 風) | `trance` | `bigroom` (キックを主音に合わせて tune) | `euro` | `chip` (三角波のキック、ハットは時々 `noise: metal`) |
| パーカッション | コンガ / リム / カウベル | ボンゴ / コンガ風のタム | トライバルタム / リム | カウベル / タンバリン風のハット | (なし) |
| リード | house_piano / house_organ / fm_bell | supersaw / trance_lead | bigroom_lead / FM ブラス | euro_thick_lead (6/10) / euro_hyper_saw (2/10) / euro_lead / supersaw + 矩形波 | chip_lead / chip_pwm_lead (しゃくりの有無) |
| ベース | house_organ_bass (3/7) / house_fm_bass (3/7) / 鋸歯状波 + sub (1/7) / acid (アシッドのパターン) | trance_rolling_bass / acid (トランス用に明るく) | グロウル (bigroom_growl + drive) / reese / 鋸歯状波 + drive | euro_bass / fm_bass | chip_tri (4 bit 三角波) |
| lead2 (オクターブ上の重ね) | fm_bell | trance_pluck | 細いパルス + ビブラート (従来) | euro_lead | (なし) |
| keys (鍵盤) | (リードが鍵盤なので使わない) | fm_epiano (従来) | fm_bell | euro_piano | (なし) |
| vox (歌メロ・ロングトーン) | choir_pad | string_pad | glass_pad | 矩形波 + ビブラート (従来) | (なし) |
| コード | house_stab / house_organ / house_piano (リードと別の鍵盤) | ゲート: trance_gate / pad | pluck / bigroom_pluck | euro_brass (+ ドロップ頭のオーケストラヒット) | (なし) |
| アルペジオ | (なし) | trance_pluck / fm_bell | pluck | ks_pluck (ハープ) / 三角波 | chip_pulse12 / chip_pwm_sweep |
| パッド | warm / pwm | pad / sweep | dark / glass | string (2 倍) / choir | (なし) |
| 揺れ物 (パッド・コード・リード共通) | flanger / phaser / chorus | chorus / flanger / phaser | 同左 | chorus / phaser | (なし) |
| リードのディレイ | 0.75 / 0.5 / 1.5 拍 | 同左 | 同左 | 同左 | 0.5 / 0.75 拍 (エコー) |
| ホールの大きさ | 0.6 / 0.66 / 0.72 (短め) | 0.78 / 0.85 / 0.92 | 同左 | 同左 | (リバーブなし) |
| スウィング (16 分) | ハット・シェイカー 54.7 / 56.3 / 57.8 % | (なし) | (なし) | (なし) | (なし) |
| ビットクラッシュ | | | | | 6 / 7 / 8 bit |

ベースの音色はパターンとの相性で直す: アシッドのパターン (`bass_acid`、スライド付き) は必ず acid、acid は他のパターンでは使わない。
reese は長い音のパターン (`bass_sus` / `bass_dot4`) だけで、他はグロウルにする。長い音のパターンはベースの音量を 2 dB 下げる。

### パート別のチェーン

| パート | チェーン | 配置 |
|---|---|---|
| kick | `eq` (low +2 @ 80, mid -3 @ 350, hp 30) | 中央・ドライ。サイドチェインの検出元 |
| clap / snare | `eq` (hp 200) または `filter` (hp、ビルドで開く) → `reverb` (ルーム) | 中央。ビルドのロールでリバーブを深くする |
| hat / ohat | `eq` (hp 400〜500, high -2 @ 10 kHz) → `notepan` (hat のみ alternate 0.25)。ユーロビートのオープンは decay 0.25 (-20 dB まで約 110 ms ≒ 16 分 1 つ) で 0.2。ハウスのハットは tone 0.45 + `eq` の lp 11 kHz (少し暗く)、音量 0.26 | hat +0.15 / ohat -0.2 |
| perc | `eq` (hp 150) → `notepan` (random 0.6) → `delay` | ノートごとにランダム |
| shaker (house) | hat (tone 0.35、decay 1.4、attack 4 ms) → `eq` (hp 600, lp 9000) → `comp` (source kick, 3 dB) | -0.7 s |
| crash | `eq` (hp 300, high -2) → `width` (1.4) | -0.15 |
| riser | `eq` → `phaser` (掃引) → `delay` → `reverb` (0.9) | 中央 |
| fall | `eq` → `delay` (1 拍) → `width` | 中央 |
| bass | (`drive`) → `eq` (hp 35、サブと分けるときは hp 110) → (`phaser`) → `comp` (source kick、ratio 8、attack 1、リリースはテンポから。下記) → (acid のみ `delay`) | 中央・ドライ |
| sub (40% の曲) | `preset: sub_bass` → `eq` (hp 30, lp 200) → `duck` (source kick, depth 0.85, release 0.8 拍) | 中央・ドライ。ベースの配置を写す (follow: root、2 オクターブ下)。ベースが裏打ちだけなら持続音 (`bass_sus`) にしてキックでうねらせる |
| kick_sc (trance / EDM の 50%) | キックと同じ音源、volume 0 | ゴーストキック。ブレイクでも鳴らし、キックの無い区間でパッドのポンピングを続ける |
| pad | 曲ごとに選ぶパッド系プリセット → `eq` (hp 180, low -3) → 揺れ物 → `reverb` (ホール) → `duck` (source kick (kick_sc があればそちら)、depth: EDM 0.7 / trance 0.6 / house 0.45 / 他 0.3、release 0.9 拍) → `width` (1.3) | ブレイクで reverb 0.45・width は元の 1.15 倍 (`BREAK_WIDTH`)、終わりで元の値へ。duck をリバーブの後に置くので残響ごとポンピングする |
| pad2 | 高域のパッド (air / glass / choir / string から pad と別のもの) → `eq` (hp 400) → `chorus` → `duck` (pad の 0.7 倍) → `width` (1.6) | volume 0.08、1 オクターブ上。ブレイク・ドロップの山の 4 小節・アンビエントのアウトロ |
| chords | `eq` (hp 200〜250) → 揺れ物 / `tremolo` → `comp` (3〜9 dB) → `delay` (0.75 拍) または `width` (ゲート) | -0.15 |
| arp | `eq` → `notepan` (alternate 0.35) → `comp` (4 dB) → `delay` (ピンポン) | ビルドでディレイを深く |
| lead | `eq` (hp 150〜300, mid2 +2 @ 3 kHz) → (`drive` / `crush` / `tremolo`) → 揺れ物 → `comp` (3〜5 dB) → `delay` (ピンポン) → `reverb` | 中央。ドロップ最後の小節でディレイを投げる |
| lead2 | ジャンル別の音源 (上の表) → `eq` (hp 400, high -2) → `comp` → `delay` (0.5 拍) | +0.25 |
| keys | ジャンル別の音源 → `eq` → `chorus` → `comp` → `delay` → `reverb` (mix 0.3、ブレイクで 0.38) | -0.1 |
| vox | ジャンル別の音源 → `eq` → `chorus` → `comp` → `delay` → `reverb` (プレート風) | 中央 |
| rev_crash / rev_clap | `reverse: true` のクラッシュ (decay 3、`swell: 3`) / クラップ (decay 4) → `eq` (hp 300) → `width` | 小節頭でちょうど切れる。リバースシンバルは 2 拍〜4 小節の可変長で、どの長さでも後半に立ち上がる |
| rev_kick | `reverse: true` のキック (decay 2.5、キットは曲と同じ) → `eq` (hp 40) | 中央 |
| uplift / downlift | `uplifter` / `downlifter` → `eq` (hp 200〜250) → (downlift は `delay` 1 拍) → `width` | |
| impact | `impact` → `eq` (hp 25, lp 8k) → `delay` (1 拍, mix 0.2) | ドロップ頭 |
| subdrop | `sub_drop` → `eq` (hp 25, lp 200) → `duck` (kick, 0.5) | ドロップ頭 |
| orch (eurobeat) | `orch_hit` (follow: chord、`[1, 1 5 8 10]`) → `crush` (8 bit・ホールド 2・mix 0.5) → `eq` (hp 70、+2 dB @ 1.5k、lp 5k) → `comp` → `delay` | ドロップ頭・キメ・サビのフレーズ頭・リフの合いの手・展開の直前の合いの手 (「オーケストラヒット」)。2026-12-18 から層 (`orch_*`) を重ねる。いまは低域・中域の芯・高域・頭の金属的な打撃の 4 層 (docs/genres/eurobeat.md 7 章) |
| orch (EDM・trance) | `orch_hit` → `crush` (同上) → `eq` (hp 70、lp 5k) → `comp` → `delay`。音量 0.14 | 展開の直前の合いの手とその後の頭の 1 発だけ |
| orch (nu-disco) | `disco_strings` (A 5 ms・D 0.15 s・S 0・R 0.12 s) → `eq` (hp 200、−2 dB @ 3.5k) → `comp` → `delay`。音量 0.22 | ストリングスのヒット。展開の直前の合いの手とその後の頭の 1 発だけ |
| chip_sweep / chip_fall | `riser` / `fall` (`noise: lfsr`) → `eq` → `crush` | チップチューンだけ |
| master | `eq` (hp 25, mid -1 @ 300, mid2 +1 @ 3k) → `comp` (2:1, -10 dB) → リミッタ | |
| chiptune | lead / pulse2: `crush` (+ lead は `delay` のエコー)、arp: `crush` → `notepan`、tri: `eq` (hp 35) | Pulse1 -0.2 / Pulse2 +0.3。サイドチェイン・リバーブなし |

リバーブは 1 曲 5〜6 本 (clap・snare・riser・pad・lead・keys か vox)。変わり目の FX はリバーブを使わない (逆再生はそれ自体が膨らむ形、インパクト・リフターはディレイで尾を引かせる)。

### パッドのプリセット

`pad` を土台にした 8 種 (`crates/core/src/synth.rs`)。作曲は曲ごとに 1 つ (ハウス: warm / string / pwm / pad、トランス: pad / sweep / string / warm、
EDM: pad / pwm / sweep / dark、ユーロビート: string (2 倍) / pad / choir / pwm) と、高域の重ね (`pad2`、air / glass / choir / string から、
ハウス 50% / トランス・EDM・ユーロビート 75%) を選ぶ。

同じ 3 和音 × 4 小節を描いたときの、`pad` との RMS の差 (`cargo test --release -- --ignored preset_report --nocapture`):

| preset | 内容 | RMS (pad 比) |
|---|---|---|
| `pad` | (基準) -10.1 dBFS | 0 |
| `warm_pad` | saw × 5、ローパス 1.1 kHz、アタック 0.8 秒 | +0.2 dB |
| `string_pad` | saw × 4、ローパス 3.2 kHz、ディレイビブラート | +0.2 dB |
| `choir_pad` | パルス × 3 + 1 oct 上の三角波、バンドパス (声のアー風) | -1.1 dB |
| `glass_pad` | FM (比 2)、env2 で変調指数を減らす。鐘の倍音が長く残る | +1.0 dB |
| `sweep_pad` | saw × 5、フィルタエンベロープで 2 秒かけて開き、16 拍周期の LFO で開閉 | +0.2 dB |
| `dark_pad` | 三角波 × 3 + sub、ローパス 900 Hz | +0.7 dB |
| `pwm_pad` | パルス × 2、LFO でパルス幅を揺らす (PWM) | +1.0 dB |
| `air_pad` | saw × 4 + ノイズ、ハイパス 300 Hz (息・空気感) | -2.5 dB |

どれも ±3 dB 以内 (テストで確認。描画の負荷も pad と比べて確かめる)。

`glass_pad` は最も重い: FM はユニゾン 3 本 + モジュレータで 1 サンプル・1 ボイスあたり正弦波を 4 回計算し (saw の
polyBLEP より重い)、リリースも 2 秒と長い。負荷は他の処理と並ぶと揺れるので、各プリセットを 5 回の最小値で測り、
そのたびに pad も測り直して比べる。軽くするなら unison 2 (中央のボイスが無くなりうなりの質が変わる) や release 1.2 秒
(余韻が短くなる) があるが、しきい値の内側なので音は変えていない。
`PRESET_EXTRA="glass_pad, unison: 2;glass_pad, release: 1.2"` で上書きした版も並べて測れる (判定には入れない)。

### トランスのブレイク明けのキックのフェードイン

ブレイクの直後のビルドで、キックを「高域だけの薄い音」から少しずつ低域まで戻し、ドロップの頭で元の音にする
(`kick_fade_in`、`crates/compose-std/src/compose/arrange.rs`)。キックのトラックのオートメーションで書く:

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
5 小節目 -24.1 dB → 7 小節目 -18.7 dB → ドロップ頭 -16.3 dB (テスト `break_build_kick_fade`、曲全体の RMS -15.5 dBFS)。

(2026-12: ハウス・テクノ・EDM にも広げ、ブレイク明けのビルドは必ずフェードインする。docs/structure.md 3.9、テストは `break_build_kick_fade` に改めた)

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

### リリースカットピアノ (`sound/cut.rs`、2026-12)

ピアノの余韻をプツッと切り、切れた後の無音をリズムとして聞かせる。使う曲は専用の乱数 (`release-cut:<ジャンル>`) で決め、使わない曲は変わらない。

| ジャンル (`SoundDef::cut`) | 切るトラック | 使う曲 |
|---|---|---|
| piano-house | ドロップのリフ `stab_loop`、和音 `chords` (ピアノの音色のとき) | 3 割 |
| acid-house | 和音 `chords` (この曲はピアノにする) | 3 割 |
| future-house | 鍵盤 `keys` (この曲はピアノにする) | 3 割 |

- future-bass は 2026-12-29 に外した (物理モデルのピアノを音源の `damper` で切る。[genres/future-bass.md](genres/future-bass.md) 29 章)。
- リリース 20 ms (約 24 ms で −40 dB)。10 ms 以下では `house_piano` の低い音の切れ際がプツッと跳ねるので、少し長くした。
- 残響・ディレイは外す (バスへも送らない)。残響は mix 0.1 でも、切った後に −12 dB 残る。
- future-house の鍵盤は、残響とディレイが作っていた左右の広がりの代わりに 2 声のユニゾン (`detune` 0.06・`spread` 1.0) で広げる。
- 弱い OTT (`ott` の depth 0.3) で硬くし、下がった分の音量を元の音色に揃える (`cut::PIANOS`)。
- 後ろに休符の無い音は、頭を動かさずに 0.65 倍ほどに縮めて隙間を空ける。
- 音色の揺らぎとチェーンの型の後、音量のバランスの前に掛ける (前だとリリースと残響が上書きされる)。
- 検査: `release_cut_piano` (割合・残響なし・隙間)、`release_cut_piano_sound` (切れ際・跳ね・大きさ)。
- 出典 (リリースを最短に・残響を切る・OTT を挿す): https://yon-music.com/release-cut-piano/ 、https://myonmyonnet.com/releasecut/ 。
  秒数・深さ・縮める割合はこのエンジンで測って決めた値。

### ベースの音の長さの強弱 (`sound/bass_len.rs`、2026-12)

同じ打点のまま、拍の頭を短く、8 分の裏を長くして弾ませる。tech-house・prog-house・deep-house・nu-disco・french-house の `bass` で、
4 割の曲 (`SoundDef::bass_len`、専用の乱数 `bass-len:<ジャンル>`)。使わない曲は変わらず、使う曲も音の頭・高さ・強さは変わらない。

| 位置 | 長さ |
|---|---|
| 拍の頭 | 書いた長さの 0.6 倍、0.24 拍まで |
| 間の 16 分 | 0.75 倍 (拍の頭に音の無い型では、短い側として 0.6 倍) |
| 8 分の裏 | 次の音までの 0.95 倍、8 分まで |

- 触らない型: 1 拍を超える音・タイ (スライド) のある型、全部の音が同じ位置の型 (`bass_off`)。弱いゴーストノート (@60 以下) もそのまま。
- リリースは 50 ms まで詰める (`deep_roll_bass` の 0.15 秒では、短くした音の後ろが埋まる)。
- 大きさは、書いた長さの合計の変化の半分 (dB) だけ曲ごとに補う。拍の頭はキックで沈んでいて元から小さいため。
- スウィングと強弱 (`sound::expression`) の後に掛ける (スウィングは 16 分・8 分ちょうどの長さの音しか動かせない。強弱の前だと、写しのクリップの分だけ乱数がずれて主旋律などの揺らぎまで変わる)。
- 測った値 (当たった曲を 8 曲ずつ、サイドチェインを外して頭のピークから 20 dB 落ちるまで): 短い音 79〜152 ms・長い音 141〜258 ms、
  比 1.44〜2.50。ベースの大きさは前と ±0.75 dB。検査は `bass_note_length` (3 曲ずつ)。
- 出典 (頭 6 割・裏 9〜10 割・間 7〜8 割):
  https://theproducerschool.com/blogs/featured-blogs/building-a-rolling-bassline-like-chris-stussy-the-3-note-pattern-that-defines-modern-tech-house 。
  上限の 0.24 拍・リリース・音量の補い方は、このエンジンで測って決めた値。

### テープストップ (`sound/tape.rs`、2026-12)

ドロップの直前で 1 つのパートだけ、テープの回転が落ちて止まるように音程と音量を落とす。ドラムとほかのパートは続く。
trap・big-room・electro-house・melodic-dubstep の 2 割の曲 (`SoundDef::tape`、専用の乱数 `tape-stop:<ジャンル>`)。使わない曲は変わらない。
future-bass は kawaii 型の曲の半分だけで、パートも `vox` と `chords` に絞る (`SoundDef::tape_on`。docs/genres/future-bass.md 31 章)。

- **場所**: ドロップの直前。1 曲に 1〜2 か所で、候補が多い曲は乱数で選ぶ。ギャップ (無音) のある境界では、ギャップの頭で止まりきる。
- **長さ**: 半小節か 1 小節 (乱数)。パッドは響きが長く、半小節では落ちるのが聞こえないので 1 小節だけ。
- **パート**: その間ずっと鳴っているものから、`lead` → `keys` → `chords` → `arp` → `pad` → `bass` の順に選ぶ。2 か所目はできれば別のパート。
  同じクリップを鳴らす層 (`lead2`・`sub` など) は一緒に止める。
- **落ち方**: 回転が一定の割合で落ちるときの音程 12·log2(1 − x) (半分の時点で 1 オクターブ下)。音量は後半で 0 へ。
  シンセの `mods` に `velocity` → `pitch`・`amp` を足し、深さを動かす (常に 1 の変調元が無いので、ベロシティで割って揃える)。次の音の頭で 0 に戻す。
- **残響**: 止め始める 2 拍前から残響・ディレイへ送る量を絞り、止まる間は送らない。送ったままだと、元の高さの響きに隠れて音程の落ちるのが聞こえない。
- ドラムのフィルとは重なってよい (フィルはドラムだけ、テープストップは上物とベースだけを動かす)。
- 検査は `tape_stop` (割合・ほかが変わらない・音程と音量を描画で測る)。
- 出典: ドロップの直前・1 曲に 1〜2 回・半小節〜1 小節・ドラムを残して 808 か旋律だけ止める
  https://nameonthebeat.com/en/blogs/alles-over-beats/how-to-do-a-tape-stop-effect 、EDM と trap の定番 https://squelchy.studio/modules/tape-stop 。
  big-room・electro-house・melodic-dubstep に入れるのは「EDM」からの類推。割合・パートの順・残響の絞り方・音量の落ち方は、このエンジンで測って決めた値。

### ドロップ直前の 1 音残し (`form::last_note`、2026-12)

ドロップの直前で全部を止め、最後の 1 拍に短い 1 音 (太鼓なら 1 打) だけを鳴らしてからドロップに入る。
trap・big-room・electro-house・future-house・melodic-dubstep (`SoundDef::last_note`、専用の乱数 `last-note:<ジャンル>`)。使わない曲は変わらない。

- **場所**: 2 拍以上のギャップ (`Var::Gap`) のうち 1 曲に 1 か所。いつものフィル (スネア・キックの連打、リバースシンバル) と入れ替える。
  1 拍のギャップは残響がまだ大きく、歌の 1 音が埋もれたので使わない。メロディの弱起があるギャップ・転調の直前・キメにも置かない。
  同じ所に当たったテープストップは取り消す (ほかの場所のテープストップは動かない)。
- **音**: 4 拍目の頭に 8 分 1 つ。残り半拍は空く。`lead` はドロップで最初に鳴る音を先に見せ、`vox` は直前に歌った音、スネア・クラップは 1 打。
  リバーブ・ディレイを外した専用のトラック (`gap_*`) で鳴らし、尾はドロップの頭で切る。歌は伴奏の音量なので 6 dB 上げる。
- **割合** (200 曲): trap 30.5 %・big-room 30.5 %・melodic-dubstep 30.5 %・future-house 25 %・electro-house 19 % (弱起のあるギャップが多く、これ以上は増えにくい)。
- **測った値**: 1 音は直前の残響より 6〜65 dB 大きい (試作の 45 曲。小さいのは残響の大きい big-room と、クラップの future-house)。ドロップの頭の 1 拍は前と ±0.4 dB。
  テープストップを取り消した曲は、ベースの鳴り始めが変わるので頭も動く (trap の 1 曲で +1.0 dB)。検査はこの曲を描画の比較から外す。
- 検査は `last_note_before_drop`。
- 出典: 最後の 2 拍ほどを残響の送りごと止めて、フィルかシンセだけを鳴らす https://www.musicradar.com/how-to/6-essential-build-up-edit-and-fill-tricks 。
  ドロップの前の半小節〜1 小節の無音がよくあり、その代わりに声のサンプルを置く (例は big room の Animals) https://www.edmprod.com/ultimate-guide-build-ups/ 。
  trap・big-room・melodic-dubstep・future-house の「無音 + ワンショット」は構成の回答の表 (docs/form_per_genre.md)、future-house のクラップ 1 発は docs/genres/future-house.md。
  electro-house に入れるのは類推。スネア・リードを残すこと、割合・位置・音量は類推か、測って決めた値。

### 隙間で広がる残響 (`sound/space.rs` の `ShareDef::bloom`、2026-12)

主旋律 (`lead`) と鍵盤 (`keys`) の残響を、音が鳴っている間は引っ込め、音の隙間で前より大きく響かせる。uplifting・prog-house の全曲 (乱数は引かない)。

- **配線**: 2 つのトラックのホールへの送りを専用のホール `verb_lead` (残響の設定は `verb_hall` と同じ) に替え、返りの後ろに `comp` を置く。
  サイドチェインは送っているトラック自身。ディレイ・部屋・シマー・ほかのパートの残響は変えない。
- **二重に掛けない**: prog-house の `verb_hall` にはキックのダッキング (`pump`) があるので、同じバスには足さない。主旋律と鍵盤の残響はキックでは沈まなくなり、代わりに自分の音で沈む。
- **値**: 比 4:1・アタック 5 ms・リリース 200 ms (出典)。しきい値 −18 dB と返りの 1.5 倍は測って決めた。検出は fader の前なので、曲の音量の割り当てに左右されない。
- 歌メロ (`vox`) は外した。主旋律と同時に鳴って両方のコンプで下がり、6〜11 dB 沈んだ (隙間でも戻らない)。
- リバーブの `duck` は使わない。効きが送る量で変わり、リリースが 50 ms と短い。
- 測った値 (seed 1〜6 の前後。主旋律と鍵盤の残響だけ。隙間は 1 拍以上空いた所の半拍後から。uplifting の 4・6 と prog-house の 4 は、残響の聞こえる隙間が無い):

| | uplifting | prog-house |
|---|---|---|
| 鳴っている間の残響 (dB) | −4.9〜−1.1 | −3.4〜−0.5 |
| 隙間の残響 (dB) | +0.9〜+2.9 | +0.5〜+4.3 |
| 全体の RMS (dB) | −0.18〜0.00 | −0.13〜−0.04 |
| 左右の相関 (差) | +0.00〜+0.05 | +0.01〜+0.03 |
| モノラル化で減る量 (dB、差) | +0.00〜+0.13 | +0.03〜+0.08 |

- この表は uplifting に合いの手 (docs/melody.md 6.26) が入る前の版で測った。合いの手の鍵盤は弱く弾くのでコンプがあまり効かず、返りの 1.5 倍で
  約 1 dB 大きくなった。uplifting の鍵盤の返しの強さを 26 → 22 にして元の大きさに戻した。
- 検査は `reverb_blooms_in_gaps` (3 曲ずつ)。隙間は主旋律と鍵盤のどちらも鳴らない所で、ビルドのロールが鳴っている所は数えない
  (旋律の指標用の `expand` はロールを除くので、上の表の隙間にはビルドの頭の 1 か所が混ざっていて、広がりが小さめに出ている。
  外すと、seed 1〜6 の隙間のある曲はどれも +2.5 dB 以上)。ドロップ直前のギャップも、残響を切って「間」を作る所なので対象外。
- 出典: 返りのリバーブの後ろに外部サイドチェインのコンプ、4:1・アタック 5〜10 ms・4〜6 dB
  https://www.myloops.net/reverb-and-delay-techniques-for-emotional-trance 、アタック約 5 ms・リリース約 200 ms
  https://www.myloops.net/creating-trance-plucks-that-cut-through-the-mix 。どちらもトランスの記事で、prog-house に入れるのは類推。

### ドラムキット (`kit`)

同じ `kind` でも、キットで合成パラメータ (キック: 終点の音程・ピッチの掃引量と時定数・減衰・クリック・歪み・胴の波形、
スネア: 胴の音程と量・ノイズの量と長さ・ノイズの HPF、クラップ: バンドパス・バーストの数と間隔・尾、ハット系: フィルタ・
金属音の割合と周波数・減衰、タム: 音程・ピッチの落ち方) をまとめて切り替える。作曲はジャンルごとに 1 つのキットを使い、一部のジャンルは曲ごとに替える (下の「曲ごとのキット」)。

| kit | キック | スネア / クラップ | ハット | タム | 根拠 |
|---|---|---|---|---|---|
| `basic` | 48 Hz、掃引 ×4 / 30 ms、減衰 0.15 秒 | 185 Hz の胴 / 前打ち 3 (10 ms 間隔) + 主バースト | 金属音 40% | 110 Hz | 従来の音 (既定) |
| `house` | 56 Hz、掃引 ×6 / 18 ms、0.11 秒、クリック多め・歪み少なめ (丸く短い 909 風) | 200 Hz・ノイズ多め・HPF 2.2 kHz / 前打ち 4 (8 ms) + 主バースト | 金属音 20%・明るい (909 のハットはノイズ寄り) | 165 Hz・落ちが小さい (コンガ風) | genres.md 1.4・1.7、[Perfect Circuit][pc]: 909 のキックはピッチエンベロープの VCO + 短いクリックの経路 |
| `trance` | 50 Hz、掃引 ×8 / 25 ms、0.13 秒 (長めでサブ) | 長いテール (0.12 秒) / 0.16 秒の尾 | 少し長く明るい | 125 Hz | genres.md 2.4・2.7 |
| `bigroom` | 50 Hz、掃引 ×9 / 16 ms、0.21 秒、歪み 3.5 (音程の残る硬いキック)。作曲は曲の主音に tune を合わせる | 胴が太い / 前打ち 3 (12 ms) + 主バースト・0.2 秒の尾 (厚いレイヤー) | 暗め | 85 Hz・大きく落ちる (トライバル) | genres.md 3.4、[Splice][spl]: big room のキックは音程の付いた低域を伴う、[WA][wa] |
| `euro` | 62 Hz、掃引 ×8 / 10 ms、0.09 秒、クリック最大 (速く硬いアタック) | 230 Hz・短い / 前打ち 2 + 主バースト・短い (シンセドラム) | 金属音 60%・周波数 ×1.3 (ライド寄り) | 140 Hz・大きく落ちる (シンセタム) | genres.md 4.4・4.7 |
| `deep` | 52 Hz、掃引 ×4 / 24 ms、0.13 秒、クリック少なめ・歪み少なめ (柔らかく丸い) | 190 Hz・ノイズ少なめ・HPF 1.8 kHz / 短めのクラップ (尾 0.15 秒) | 暗め (ride 以外は tone を抑える) | 150 Hz・落ちが小さい | genres.md 5c.4、new_genres.md の deep house |
| `dub` | 46 Hz、掃引 ×5.5 / 26 ms、0.18 秒 (深く少し長い)。作曲は主音に tune | 180 Hz の太い胴 (量 0.7・0.08 秒)・ノイズの尾 0.16 秒・HPF 1.4 kHz (作曲は clap のトラックにこのスネアを当てて 3 拍目に) / クラップは尾 0.18 秒 | 少し暗い (フィルタ ×0.9) | 115 Hz | genres.md 5d.4 |
| `chip` | 4 bit の三角波、50 Hz、掃引 ×3 / 40 ms | 三角波の胴を少し + ノイズ / 前打ち 1 + 主バースト | 金属音なし (純ノイズ。`noise: lfsr` / `metal`) | 三角波 | genres.md 5.4・5.7、[NESdev][nes]: ノイズの短周期モード (93 / 31 ステップ) |
| `707` | 62 Hz、掃引 ×5.2 / 18 ms、0.09 秒、クリック強め | モード 5 本の胴 (190 Hz〜) + 控えめの響き線 / 前打ちが少なく余韻の短い 1.45 kHz | FM の金物 50%・短い | モード 4 本・125 Hz | [muzines の 707 の評][m7]: 実物の録音、キックは「strong and punchy」、スネアは「mellow and rounded」、クラップは電子的、オープンハットの余韻は短い。数値は推測 |
| `live` | 55 Hz、掃引 ×5 / 20 ms、0.13 秒。150 Hz より下は歪ませない | 膜のモード 8 本の胴 (180 Hz〜) + 響き線 / クラップは house と同じ | FM の金物 55%・少し長め | モード 6 本・110 Hz・落ちが小さい | [sound_issues_plan.md](sound_issues_plan.md) の P8。どのジャンルにもまだ割り当てていない |

[pc]: https://perfectcircuit.com/signal/kick-drum-synthesis
[spl]: https://splice.com/blog/spinnin-records-big-room-house/
[wa]: https://blog.waproduction.com/how-to-create-a-big-room-kick-like-jaggs
[nes]: https://nesdev.org/wiki/APU_Noise
[m7]: https://www.muzines.co.uk/articles/roland-tr707/8027

追加した種類: `rim` (ハウスのパーカッション)、`cowbell` (ハウス・ユーロビート)、`impact`・`sub_drop`・`uplifter`・`downlifter` (変わり目の FX)。
キットは basic の同じ種類と 1 発の RMS が ±5 dB 以内 (タムは ±7 dB)。big room のキックは長く歪むぶん gain を 0.45 に下げた (曲全体で RMS が -14 dBFS を超えないように)。

### 曲ごとのキット (`SoundDef::kits`、2026-12)

ジャンルの表 (重み, 部品ごとの (キット, 音量の倍率)) から、専用の乱数 (`drum-kit:<ジャンル>`) で 1 行を選び、kick・clap・snare・hat・ohat の
キットを差し替える (`sound::kit_part`)。先頭の行が定番 (`SoundDef::kit` のまま、重み 0.5)。音符・ほかの音色は変わらない。区切りのフィルのタムはスネアのキットに揃う。
表の「ハット」はクローズドとオープンの両方、書いていない部品は定番のまま。

| ジャンル | 定番 (0.5) | 0.25 | 0.25 |
|---|---|---|---|
| acid-house | 808 | 808 のキック + 909 (`house`) | 808 のキック + 707 |
| deep-house | `deep` | 909 (`house`) | 707 |
| french-house | 909 (`house`) | 707 | 909 のキック + 808 |
| nu-disco | `disco` | 707 | `disco` のキック・スネア + 808 のクラップ・ハット |
| synthwave | `retro` (LinnDrum 風) | 707 のキック・ハット (スネアは `retro`) | 808 のハット (ほかは `retro`) |
| tech-house | `techno` | 909 (`house`) のクラップ・スネア・ハット | 707 のクラップ・スネア + 808 のオープンハット |
| electro-house | 909 (`house`) | `bigroom` のクラップ | 707 のハット |
| trap | 808 | 909 (`house`) のスネア・ハット | 707 のハット (スネアは 808) |
| eurobeat | `euro` | 707 のスネア・ハット | 909 (`house`) のスネア・ハット |
| uk-hardcore・breakbeat-hardcore | `hardcore` | `break` のスネア・ハット | 909 (`house`) のスネア・ハット |
| happy-hardcore | `hardcore` | `break` のスネア・ハット | 909 (`house`) のハット |
| prog-house | 909 (`house`) | `deep` のクラップ・ハット | `trance` のクラップ・ハット |
| uplifting | `trance` | 909 (`house`) のクラップ | 909 (`house`) のハット |
| future-house | 909 (`house`) | `bigroom` のクラップ | 707 のハット |
| detroit-techno | `techno` | 808 のクラップ・ハット | 909 (`house`) のクラップ・ハット |
| minimal-techno | `psy` | 909 (`house`) のクラップ・ハット | 808 のクラップ・ハット |
| psytrance | `psy` | `techno` のハット | `trance` のハット |
| future-bass | 808 | 909 (`house`) のスネア・ハット | — |
| piano-house | 909 (`house`) | 707 のクラップ・スネア・ハット | — |
| peak-time・hard-techno・acid-techno | `techno` | 909 (`house`) のクラップ・ハット | 808 のハット |
| gabber | `gabber` | 909 (`house`) のクラップ・ハット | — |
| rawstyle | `raw` | 909 (`house`) のクラップ・ハット | — |
| euphoric | `hard` | 909 (`house`) のクラップ・ハット | — |
| big-room | `bigroom` | `hard` のクラップ・ハット | 909 (`house`) のクラップ・ハット |

- 根拠は各ジャンルの文書。重みは案の値。
- 差し替えた部品には `live` (生ドラム寄り) を掛けない: 機材の音のまま鳴らして定番との差を残す。
- 替えるのはキックの音程を主音に合わせないジャンルだけ。サイドチェインの検出元 (`kick`・`kick_sc`) は同じ音になる。
- 倍率は `timbre_gain_report` で定番に揃えた。`timbre_levels_matched` が部品ごとに ±1.5 dB を見る。キットごとの変種の全通りは `drum_var_combos`、
  出方は `kits_vary_by_song`。
- acid-house のキックは 808 のまま: 909・707 のキックは尾が短く、曲全体の RMS が下がって `acid_house_loudness` (下限・ばらつき) から外れた。
- melodic-dubstep は替えない: `live`・`break` のスネアは、ビルドのロール (音量は絶対値で動かすので部品の倍率が効かない) が定番より小さく、
  `timbre_gain_report` で揃えるには単発が大きくなりすぎる。
- future-bass の変わり種は 909 の 1 つだけ (定番が 2/3): 0.25 を 2 つにすると、40 曲の曲数が定番と並んで `kits_vary_by_song` から外れた。
- synthwave のゲートリバーブのスネアはジャンルの型なので替えない。808 のキックも、尾が長く `kick_punch` の基準から外れるので使わない。

### 曲ごとの vox と lead2 (`sound::pick_alt`、2026-12)

`vox` (ビルド・ブリッジのロングトーン) と `lead2` (ドロップの主旋律の 1 オクターブ上の重ね) の音色を、ジャンルのファイルの表
(プリセット, 重み, 音量, 変え方) から曲ごとに選ぶ。乱数はトラックごとの専用の系列 (`alt:vox`・`alt:lead2`)。音符・ほかのトラックは変わらない。

| ジャンル | トラック | 定番 (重み) | 変わり種 (重み) |
|---|---|---|---|
| psytrance | vox | `techno_vox` (0.5) | `choir_pad` (0.28)・`glass_pad` (0.22) |
| psytrance | lead2 | `psy_lead` (0.5) | `psy_fm` (0.25)・`fm_bell` (0.25) |
| synthwave | vox | `synth_brass` (0.5) | `choir_pad` (0.27)・`string_pad` (0.23) |
| synthwave | lead2 | `synth_keys` (0.6) | `fm_bell` (0.4) |
| peak-time | vox | `techno_vox` (0.5) | `string_pad` (0.27)・`choir_pad` (0.23) |
| peak-time | lead2 | `techno_pluck` (0.6) | `techno_fm_pluck` (0.4) |
| melodic-dubstep | vox | `dub_pad` (0.5) | `choir_pad` (0.28)・`string_pad` (0.22) |
| melodic-dubstep | lead2 | `dub_keys` (0.5) | `dub_bell_keys` (0.28)・`pluck` (0.22) |
| nu-disco | lead2 | `disco_keys` (0.6) | `disco_clav` (0.4) |
| acid-techno | vox | `techno_vox` (0.5) | `string_pad` (0.27)・`choir_pad` (0.23) |
| hard-techno | vox | `techno_vox` (0.5) | `string_pad` (0.27)・`choir_pad` (0.23) |
| big-room | vox | `glass_pad` (0.6) | `choir_pad` (0.2)・`string_pad` (0.2) |
| big-room | lead2 | 細いパルス (0.6) | `pluck` (0.4) |
| piano-house | vox | `choir_pad` (0.6) | `string_pad` (0.2)・`house_organ` (0.2) |
| piano-house | lead2 | `fm_bell` (0.6) | `rhodes` (0.4) |
| euphoric | vox | `choir_pad` (0.6) | `string_pad` (0.4) |
| euphoric | lead2 | `supersaw` (0.6) | `pluck` (0.4) |
| rawstyle | vox | `choir_pad` (0.6) | `string_pad` (0.4) |

- 根拠は各ジャンルの文書。重みは案の値。
- 音量は `timbre_gain_report` で定番に揃えた (`timbre_levels_matched` が ±1.5 dB を見る)。声やガラスは暗い定番より 2〜8 kHz が多く出るので、
  マスターではなく音源のカットオフ・倍音の量で下げた。
- 出方と、ほかのトラックが変わらないことは `vox_and_lead2_vary_by_song`。
- big-room・piano-house は共通の型の音色 (`ClassicSound`) を持つので、表で選んだ音源に `Hooks::instruments` で差し替える。
- `vox` は deep-house・nu-disco・french-house・detroit-techno・minimal-techno・acid-house では 40 曲で 1 度も鳴らない。

### キックのキレ (感想 2026-12)

感想: 「キックの音が重低音を抑えて低音〜中音域のアタックを追加した方がキレが上がるかも。」

EQ のブーストは使わず、キットのキックの合成パラメータ (`synth.rs` の Kick の表と `kick_punch`) で直した:

- **重低音を抑える**: 終点の音程を少し上げ (house 52 → 56、trance 44 → 50、euro 58 → 62、deep 50 → 52、retro 54 → 57 Hz)、
  減衰を短く (house 0.13 → 0.11、trance 0.2 → 0.13、bigroom 0.24 → 0.21、euro 0.11 → 0.09、deep 0.15 → 0.13、dub 0.2 → 0.18、
  retro 0.12 → 0.105 秒)。主音に tune を合わせるキット (bigroom・techno・dub) は終点を変えない (作曲側の `kick_inst` の基準 50 / 46 Hz と揃える)。
- **低音〜中音域のアタック**: ピッチの掃引を高く速く (house ×3.5 / 22 ms → ×6 / 18 ms、trance ×5 / 35 → ×8 / 25、bigroom ×6 / 20 → ×9 / 16、
  euro ×5 / 12 → ×8 / 10、techno ×4.5 / 20 → ×5.5 / 18、deep ×3 / 28 → ×4 / 24、dub ×4.5 / 30 → ×5.5 / 26、retro ×3.5 / 20 → ×6 / 17)。
  打った瞬間は 300〜430 Hz から落ちる (「ドッ」)。加えて**打った瞬間だけ歪みを深くする** (`kick_punch`: drive への上乗せの倍率と時定数 10〜14 ms。
  house・trance・euro・retro・bigroom 3、deep 1.5、techno・dub 1)。胴が一瞬矩形に近づき、掃引中の 200〜400 Hz の 3・5 倍 (中域) が出る。
  tanh なのでピークは歪みの上限で止まる。量は `tone` 0.5 で 1 倍 (tone 0 のテクノのランブルには付かない)。
- 別のサインの層 (数百 Hz から落ちる短いサイン) も試したが、歪みの中で足すと潰れて効かず (30 ms の 100 Hz〜2 kHz +0.2 dB)、外で足すとピークが
  2〜3 dB 上がる (サイドチェインの検出が変わる) ので採らなかった。
- **chiptune は変えない**: キックは DPCM 風 (三角波 4 bit + 7 bit / 16 kHz に落とす) で、2A03 の範囲の音作りが型。
  もともと 60 Hz 未満が -10.6 dB・30 ms の 100 Hz〜2 kHz が -6.6 dB で、他のジャンルの変更後と同じくらいキレがある。
- **techno・dubstep は控えめ**: 重いキックが型なので、techno は終点・減衰を変えず掃引と歪みを少しだけ、dub は減衰を 1 割だけ短く。
- **EDM (big room) も減衰は控えめ**: 主音に合わせた音程の聞こえる長い尾が型で、`bigroom_sound` が −20 dB まで 450 ms 以上を見る。
  減衰は 0.24 → 0.21 秒 (0.16 秒まで詰めると 355 ms で落ちる) にとどめ、掃引と打った瞬間の歪みでアタックを足した。

計測 (`IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --ignored kick_report --nocapture`、seed 1 の kick トラックの 1 発。
チェーン込み。帯域はエネルギーの全体比 dB、30 ms は最初の 30 ms の 100 Hz〜2 kHz の全体比、余韻は 120 Hz 未満が -20 dB に落ちるまで、
DJ は 繋ぎの低域カット (入力 − LP 220 Hz) で残るエネルギー):

| genre | <60 | 60–120 | 120–500 | 500–2k | >2k | 30 ms % | 30 ms の 100–2k | 余韻 ms | f0 3 ms | 落ち ms | DJ カット後 | eq 後 peak |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| House | -6.0 → -7.9 | -3.2 → -3.9 | -5.7 → -4.1 | -23.2 → -14.0 | -30.7 → -25.1 | 22 → 33 | -9.3 → -6.2 | 315 → 245 | 176 → 304 | 84 → 80 | -4.1 → -2.4 | -2.2 → 0.0 |
| Trance | -5.0 → -7.5 | -3.8 → -4.1 | -5.9 → -4.3 | -21.0 → -12.3 | -35.6 → -22.8 | 12 → 22 | -10.5 → -7.2 | 380 → 315 | 234 → 403 | 87 → 85 | -4.1 → -2.4 | -4.1 → -2.0 |
| EDM | -2.5 → -2.6 | -5.0 → -5.1 | -9.5 → -9.3 | -22.7 → -18.6 | -25.4 → -22.8 | 8 → 9 | -13.5 → -12.4 | 520 → 470 | 220 → 316 | 78 → 78 | -6.4 → -6.0 | -5.1 → -5.1 |
| Eurobeat | -7.1 → -8.8 | -2.6 → -2.9 | -6.1 → -5.2 | -19.8 → -13.4 | -28.6 → -21.7 | 19 → 27 | -9.8 → -7.6 | 255 → 205 | 251 → 431 | 59 → 48 | -4.0 → -3.0 | -1.8 → -0.2 |
| Synthwave | -6.4 → -8.1 | -3.1 → -3.8 | -5.6 → -4.1 | -22.7 → -13.9 | -29.3 → -24.5 | 24 → 33 | -9.1 → -6.2 | 245 → 225 | 179 → 306 | 67 → 82 | -3.9 → -2.4 | -2.0 → 0.0 |
| DeepHouse | -5.1 → -6.2 | -3.4 → -3.8 | -6.3 → -4.7 | -25.6 → -19.5 | -38.1 → -34.5 | 21 → 28 | -10.3 → -7.5 | 270 → 245 | 145 → 189 | 94 → 96 | -4.6 → -3.3 | -2.3 → -1.0 |
| Techno | -10.9 → -10.8 | -3.0 → -3.0 | -4.0 → -4.2 | -16.9 → -14.6 | -28.2 → -25.7 | 18 → 20 | -8.6 → -8.1 | 295 → 265 | 311 → 369 | 76 → 67 | -2.6 → -2.5 | -2.9 → -1.8 |
| Dubstep | -6.3 → -6.4 | -3.1 → -3.3 | -5.7 → -5.4 | -20.6 → -17.5 | -33.6 → -30.8 | 12 → 15 | -10.4 → -9.2 | 415 → 340 | 249 → 292 | 84 → 91 | -3.9 → -3.5 | -3.8 → -2.3 |
| Chiptune | -10.6 (変更なし) | -4.1 | -2.9 | -19.9 | -24.6 | 34 | -6.6 | 225 | 179 | 91 | -2.1 | -3.0 |

- 曲中 (seed 1 の最初のドロップ 8 小節のキックだけ) も同じ向き: 500 Hz〜2 kHz は house -23.1 → -14.1、trance -20.9 → -12.7、euro -19.8 → -13.5、
  EDM -21.7 → -17.9 dB、60 Hz 未満は house -6.1 → -7.9、trance -5.3 → -7.2、euro -7.2 → -8.8 dB。
- 曲全体 (9 ジャンル × `SEEDS` 5 曲): RMS は全曲 -17〜-14 dBFS の中 (trance -15.0 → -15.7、EDM -15.4 → -15.6、euro -15.4 → -15.8、ほかは ±0.2)、
  peak は全曲 -1.00。120 Hz 未満の割合は -0.1〜-1.2 dB (house -3.4 → -4.4、trance -2.3 → -3.5、synthwave -3.9 → -4.6。ベースはそのまま
  なので薄くなりすぎてはいない)。4〜22 kHz は +0.7〜+1.2 dB (trance・EDM・euro。`master_highs` の下限の側)。モノラル化の差は ±0.2 dB。
- サイドチェイン (`PUMP_SEEDS=1 pump_report`): キックのピークが上がる (eq 後で -2〜-5 → 0〜-5 dBFS。`KICK_PEAK_DB` 0 の想定に近づく) が、
  ポンピングの深さは ±0.5 dB 以内。例外は trance で、余韻が短くなったぶんベース・コードの 1/8〜2/8 拍の下がりが 1 dB 浅い (-2.7 → -1.7 dB)。
- **DJ の繋ぎ** (`dj::Iso` の低域 0 = 入力 − LP 220 Hz): 低域を切っても残るのはアタック (中域) で、残るエネルギーは元に対して
  house -4.1 → -2.4、trance -4.1 → -2.4、euro -4.0 → -3.0、EDM -6.4 → -6.0 dB と 0.4〜1.7 dB 多い。残りのピークは変更前から元のピークと
  同じくらい (+0.6〜+2.3 dB。LP の位相のずれで頭の過渡が残る)。120 Hz 未満は切れるので、低域を入れ替える 1 拍に 2 曲のサブが重なることは
  変わらない。重なるのは数 ms の「ドッ」の中域だけ (変更前より少し聞こえる)。
- 変わるのはキック (kick・kick_sc) と、キックから作る音: リバースキック `rev_kick`、テクノのランブル (掃引の変更だけ。tone 0 なので打った瞬間の
  歪みは付かない。音量は `RUMBLE_RMS` に合わせ直される)。

nu-disco など新しいキットに同じ考え方を当てるとき: 60 Hz 未満を -7〜-8 dB、30 ms の 100 Hz〜2 kHz を -6〜-8 dB、余韻を 250 ms 以下に
置くと、ハウス・トランスの変更後と揃う。掃引は終点の ×6〜8 を 15〜25 ms で、`kick_punch` は 1.5〜3 から。回帰テストは `kick_punch`
(ジャンルごとの基準。新しいジャンルは `LIMITS` に足す)。

nu-disco (`disco`) にもこの考え方を当てた: 55 Hz・掃引 ×3.2 / 18 ms・0.12 秒 → 58 Hz・×6 / 16 ms・0.1 秒、`kick_punch` 3 / 12 ms
(seed 1 で 60 Hz 未満 -8.5 dB・30 ms の 100 Hz〜2 kHz -5.8 dB・余韻 220 ms)。

### ドラムの部品の変種 (`var`、2026-12)

マンネリ感への対策 (docs/variety.md の案 (a))。ジャンルのキットはそのままで、kick・clap・snare・hat・ohat の 5 部品が
それぞれ 3 つの変種 (`DrumParams::var` 0〜2) から曲ごとに独立に選ぶ (`sound::drum_vars`。部品ごとの乱数の系列 `drum-kick` 等なので、
旋律・和声・ほかの音色は同じ seed で変わらない)。変種 0 が従来の音で、`var` を書いていない保存済みの譜面の音は変わらない。
ジャンルの間で部品を借りない (キットの中の値をずらすだけ)。

変種は `synth.rs` の `drum_var` の表 (音程の差 半音・減衰の倍率・tone の差・音量 dB):

| 部品 | 変種 1 | 変種 2 | 備考 |
|---|---|---|---|
| kick | tone −0.35 (打った瞬間の歪みとクリックを控えた丸い音)・減衰 ×1.02 | +1 半音・減衰 ×0.85・tone +0.15 (タイト) | 主音に合わせるキット (bigroom・techno・dub) は音程を変えず tone −0.2 / 減衰 ×0.88・tone +0.15 (bigroom は長い尾が型なので減衰はそのまま)、trance も音程は上げない (終点 56 Hz 以下)。chip は減衰 ×0.7 / ×0.85 だけ |
| snare | −1.5 半音・減衰 ×1.2・tone −0.1 (太い) | +2 半音・×0.8・+0.15・−0.7 dB (高く締まる) | |
| clap | −2 半音・尾 ×1.25 (広い) | +2 半音・尾 ×0.8 (短い) | |
| hat | −1 半音・×1.35・tone −0.2・−2.3 dB (暗く長い) | +1 半音・×0.7・+1.2 dB (チック) | chip は ±音程と長さだけ (ノイズのまま) |
| ohat | −1・×1.2・−0.15・−1.3 dB | +1・×0.8・+0.1・+1.4 dB | euro は ×0.9 / ×0.8 (ライド寄りなので伸ばさない) |

- **chiptune は 2A03 の範囲**: ノイズの周期 (音程) と長さ・三角波のキックの長さだけで、フィルタ・音色は変えない。
- **キック**: どの変種も `kick_punch` の基準 (60 Hz 未満・30 ms の中域・余韻) を満たす。主音に合わせる tune はそのまま。
- **音量**: 1 発のソロの RMS を変種 0 の ±1 dB に合わせた (`drum_var_report`)。ハットの変種 2 はピークが最大 +3 dB (短く鋭いぶん)。
- **相性の表** (`SoundDef::drum_clash`。ジャンルのファイル): 全通り (3^5 = 243 × 10 ジャンル) のループを描画する `drum_var_combos` で、ピークが標準の組より
  +1 dB を超えた組を弾く (EDM のタイトなキック × 高いスネア、トランスのタイトなキック × 短いハット、チップのキック変種 1 × ハット変種 2)。
  弾かれた組は後ろの部品を次の変種にずらす。
- 合成の負荷は変わらない (変種は note_on で値をずらすだけ)。
- ポンピング (`PUMP_KICK_VAR=0〜2 PUMP_SEEDS=1 pump_report`): キックの変種で、ベース・コード・パッドの下がりは変種 0 と ±0.8 dB 以内 (変種 1 の丸いキックがやや浅く、変種 2 のタイトなキックがやや深い)。
- 曲全体 (`kick_report`、10 ジャンル × `SEEDS` 5 曲、変種は seed ごとに選ばれたもの): RMS は全曲 -17〜-14 dBFS の中 (ジャンルの平均の変化は ±0.2 dB)、peak は全曲 -1.00、
  120 Hz 未満の割合は ±0.5 dB、モノラル化の差は ±0.05 dB、4〜22 kHz は ±0.5 dB。EQ のブーストは使っていない。
- 保存済みの譜面: `var` を書かない譜面の PCM は変わらない (examples と tests/fixtures を描画して比較。変わったのはキット `disco` を使う `gen_nudisco.yaml`・`genre_sounds.yaml` だけで、disco のキックのキレの分)。

### ドラムの刻みの変種 (`rhythm::drum_grooves`、2026-12)

マンネリ感への対策の続き (docs/variety.md の「同じドラムの型」)。ドロップ (リフ) とヴァースのハット・クラップ / スネア・
オープンハット・パーカッションの刻みを、曲ごとに部品ごとの乱数の系列 (`drum-groove-*`) で候補から選んで差し替える。
2 回目以降のドロップは 3 割でハットを次の候補へ進める (後半の山で刻みが変わる)。パターンは `rhythm::DRUMS`
(1 小節・16 分の格子。スウィング `sound::groove` はそのまま掛かり、書いた強弱は `sound::expression` が保つ)。

| 部品 | 候補 (先頭が従来) | ジャンル |
|---|---|---|
| ドロップのハット | `sixteenths` / `hat_skip` (拍頭を抜いた 16 分) / `hat_gallop` (1 e . a) / `hat_8_16` (8 分 + 拍の最後の 16 分) | ユーロビート (C C O - が型) 以外。シンセウェーブは 2 小節周期のフリック付きの 16 分 (`sw_hat`) が型なので `sw_hat` 2/3・`sw_hat_8_16` (8 分 + 16 分 + フリック) 1/3 |
| ヴァースのハット | `eighths` / `hat_8_push` (小節の最後に 16 分の押し) / `hat_8_gap` (4 拍目の頭を抜く) | ユーロビート以外 |
| クラップ / スネア | `backbeat` / `clap_push` (4 拍目の前の 16 分) / `clap_drag` (4 拍目の後の 16 分)。2・4 拍は必ず残す | 2・4 拍だけが型のニューディスコ・シンセウェーブ以外 (ユーロビートはスネア) |
| オープンハット | `offbeat` (2/3) / `ohat_24` (2・4 拍の裏だけ) | テクノ・EDM・シンセウェーブ (裏のオープンが型のハウス・ディープハウス・ニューディスコ・トランス・ユーロビートは固定) |
| パーカッション | 既定の型 / 対の型 (`perc_house2`・`perc_trance2`・`perc_tribal2`・`perc_euro2`) | ハウス・トランス・EDM・ユーロビート (ほかは既に曲ごとに選んでいる) |

- 変えないもの: キックの 4 つ打ち、セットアップ・イントロ・ビルド・ブレイク・アウトロ、展開直前の変化 (`acc_*`)・フィル・ロール。
  候補は元の型と同じ小節数 (配置の長さを変えない)。ジャンル固有の差し替え (`synthwave::verse_beat` など) の後に呼ぶ。
- 同じ seed で変わるのはドラムのトラックだけ: 刻みの変種の強弱の揺らぎは別の乱数の系列 (`expression-groove`) で付け、
  `expression` の系列は替える前の clip で付けた時と同じだけ進める (`expression::groove_origin`)。10 ジャンル × 9 曲を生成し直して、
  ドラム以外のトラック・clip が変わらないことを確かめた。
- ダブステップ (ハーフタイム・ジャングルの要素を曲ごとに選ぶ) とチップチューン (2A03 の 3 声の型) は対象外。
- 曲全体 (`kick_report`、10 ジャンル × `SEEDS` 5 曲): RMS は全曲 -17〜-14 dBFS の中で、ジャンルの平均は部品の変種だけの時と ±0.15 dB、
  peak は全曲 -1.00、120 Hz 未満・モノラル化・4〜22 kHz も ±0.2 dB。
- 直近 5 曲に同じドラムの型がある割合 (`sameness_report`、20 曲の連続 × 5): synthwave 64 → 34%、nu-disco 60 → 21%、
  deep house 85 → 22%、house 91 → 15%、techno 53 → 2%、EDM 85 → 6%、trance 77 → 12%、euro-beat 91 → 44%。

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
(2026-12-19 から vox の基準はダンス系のジャンルの中央値。ダンス系でないユーロビートなどは中央値 + 3 dB と比べる。ユーロビート 1 つを
基準にすると、ユーロビートの音作りの変更でほかのジャンルが外れた)
(テスト `melody_parts_per_genre`。RMS: keys トランス -18.7 / EDM -20.4 / ユーロビート -19.2 dB、lead2 ハウス -32.3 / トランス -33.9 /
EDM -31.2 / ユーロビート -32.7 dB、vox ハウス -25.9 / トランス -26.0 / EDM -26.6 / ユーロビート -21.4 dB)。
vox の EDM は最初 PWM パッドにしたが、ユーロビートの矩形波と距離 0.21 と近かったので FM のガラス (glass_pad) にした (0.62 以上)。

ベース・パッドの平均距離はほぼ変わらない (同じ役割の音は帯域の形が似る) が、同一音源の共有は無くなった。
パッドの最小 (trance-euro 0.30) とリードの最小 (0.28) は、どちらも supersaw 系・ストリングス系で近い。

ドラムは改善前、ダンスジャンルどうしでクラップ・オープンハットなどが全く同じ音 (距離 0.00) だった。改善後はどのパートも同一音源の共有が無い
(ベースのアシッドはハウスとトランスでパラメータを変えた)。

### 変わり目の FX (`crates/compose-std/src/compose/transition.rs`)

`fx_at(b, Fx::X, bar, beats)` が「`bar` 小節の頭に向けて FX を置く」汎用の関数 (lead-in 系 = リバースシンバル・リバースキック・
リバースクラップ・アップリフターは `beats` 拍かけて膨らみ `bar` の頭でちょうど切れる。他は `bar` の頭から鳴る)。
ジャンルに無い FX (チップチューンでのリバースシンバルなど) は何もしないので、転調の前兆など他の箇所からも呼べる。
セクション境界への配置 (`transitions`) は、境界の重要度とジャンル・シードで種類と有無を変える:

| 境界 | 置くもの (確率はジャンル別) |
|---|---|
| ドロップ (サビ) の頭 (重要度 3) | 直前にリバースシンバル (house 70% / trance・euro 85% / EDM 60%、長さは下の「リバースシンバルの長さ」)、そうでなければリバースクラップ 2 拍。ビルドの最後の 1 拍 (キックが止まる) にリバースキック (EDM 55% / house 35% / trance 25%)。trance・EDM は 40% でビルドの最後の 4 小節にアップリフター。頭にインパクト (EDM 85% / trance 60% / euro 40% / house 25%) とサブドロップ (EDM 80% / trance 50%)。ユーロビートは 70% でオーケストラヒット |
| ブレイクの入り (重要度 2) | house・euro はダウンリフター (60%)、他は時々インパクト (trance・EDM は既存の fall がある) |
| ブレイク明け (重要度 2) | リバースキック / リバースクラップ / リバースシンバル (1〜2 小節) のどれか |
| その他のセクション頭 (重要度 1) | 40% で短いリバースシンバル (2 拍、直前が 16 小節以上なら 1 小節)。アウトロの頭は 50% でダウンリフター |
| ドロップ内の 8 小節フレーズの頭 (重要度 0) | 30% で短いリバースシンバル、20% でリバースクラップ (ユーロビート以外) |
| 転調する小節 (予兆) | 頭に向けて 1 小節のリバースシンバル (チップは LFSR ノイズのスイープ)。境界の FX が既にあるとき・キメの直後は置かない。和音の予兆 (`harmony::foreshadow`) とライザーに重ねる |
| チップチューン | 現代的な FX は使わず、山の主題の前に LFSR ノイズのスイープ (70%)、ブリッジの頭に下降ノイズ (60%) |
| ウインドチャイム (別の乱数系列) | ブレイクの頭から 0.75 拍の下降、落ちサビ・ブリッジの頭に向けて 0.75 拍の上昇。後はリバーブの尾が約 1 小節 (確率は下の「楽器系の音源」) |

キメ (ユーロビートの転調前の小節。キック・ベース・パッドの 3+3+2) の直後には吸い込み系を置かない。全て 4 小節グリッド上の小節頭に置き、clip 名を `fx_` で
始める (4 小節グリッドの検査では飾りとして扱う)。25 曲 × ジャンルの配置数 (テスト `transition_fx_variety`):

| ジャンル | rev_crash | rev_clap | rev_kick | uplift | impact | subdrop | downlift | orch | chip_sweep | chip_fall |
|---|---|---|---|---|---|---|---|---|---|---|
| house | 67 | 30 | 23 | | 16 | | 27 | | | |
| trance | 94 | 25 | 17 | 17 | 43 | 23 | 14 | | | |
| edm | 79 | 31 | 40 | 16 | 53 | 45 | 17 | | | |
| eurobeat | 123 | 9 | | | 45 | | 13 | 65 | | |
| chiptune | | | | | | | | | 57 | 18 |

配置の内訳 (セクション × 種類) は `cargo test --release -- transition_fx_variety --nocapture` で出る。

#### リバースシンバルの長さ (2026-12)

「短いときがある」の指摘で、2 拍・1 小節に 2 小節・4 小節を足した (`transition::rev_lens`)。向かう先の重要度と直前のセクションの小節数で決める:

| 向かう先 | 直前のセクション | 長さ (拍: 重み) |
|---|---|---|
| ドロップ (サビ) の頭 | 16 小節以上 | 16: 0.3 / 8: 0.4 / 4: 0.3 (トランスは 16: 0.45 / 8: 0.35 / 4: 0.2) |
| ドロップ (サビ) の頭 | 8〜15 小節 | 8: 0.5 / 4: 0.4 / 2: 0.1 |
| ドロップ (サビ) の頭 | 8 小節未満 | 4: 0.7 / 2: 0.3 |
| ブレイク明け | 16 小節以上 / 未満 | 8 / 4 |
| その他のセクション頭 | 16 小節以上 / 未満 | 4 / 2 |
| ドロップ内のフレーズ頭・ギャップのフィル | | 2 拍・半拍〜2 拍 (従来どおり) |

ドロップの頭の抽選は従来の長さの抽選と同じ 1 回 (境界の FX の乱数系列は変わらない)。他は乱数を引かない。
長くても間延びしないよう、音源に膨らみのカーブ `swell` (ドラムのパラメータ。音長の中の位置 x で音量を x^swell 倍し、シンバルの減衰を音長ぶん伸ばす)
を付けた。どの長さでも同じ形になる (2026-12 に 1.5 → 3。下の「リバースシンバルの膨らみの形」。テスト `reverse_ends_on_bar`)。
置き場所の検査はテスト `rev_crash_lengths`、計測は `cargo test --release -- --ignored rev_crash_report --nocapture`。

7 ジャンル × 3 曲 (seed 1〜3) の長さの分布 (拍: 数) と、リバースシンバルが曲全体の >4 kHz / >8 kHz のエネルギーに占める割合:

| ジャンル | 前 | 後 |
|---|---|---|
| deep house | 2: 6 / 4: 5 | 2: 5 / 4: 1 / 8: 5 |
| house | 2: 5 / 4: 4 | 2: 4 / 4: 3 / 8: 2 |
| techno | 2: 9 / 4: 5 | 2: 4 / 4: 5 / 8: 3 / 16: 2 |
| EDM | 2: 4 / 4: 6 | 2: 3 / 4: 4 / 8: 3 |
| trance | 2: 10 / 4: 6 / 8: 2 | 2: 6 / 4: 5 / 8: 5 / 16: 2 |
| dubstep | 2: 8 / 4: 5 | 2: 5 / 4: 5 / 8: 3 |
| eurobeat | 2: 12 / 4: 9 | 2: 9 / 4: 5 / 8: 6 / 16: 1 |

曲の >4 kHz に占める割合は 21 曲中 20 曲で下がった (-10.3〜-18.4 dB → -12.0〜-19.7 dB。上がったのは 4 小節が 2 本ある techno 3 の
-14.3 → -13.6 dB)。前半が小さいので、長くしても高域の総量はむしろ減る。曲の RMS / peak は ±0.01 dB。
ドロップ頭への吸い込みはビルドのライザー・スネアのロールと重なる (重なる数は前後で同じ。1 曲 1〜4 か所) が、長くなった区間の大半では
リバースシンバルが -9 dB 以下なので、ライザーの上昇やロールを覆わない。メロディのロール (rlead / rkeys) とは重ならず、ウインドチャイムとは 3 か所 (ブレイク明けの上昇と同じ小節)。
ギャップ (セクションの最後の 1〜2 拍で入力ゲインを絞る) の前では、フィルが吸い込み (Swell) でない限り吸い込みはギャップの頭で切れる (従来どおり。
長くなっても切れる位置は最後の 1〜2 拍で、2 小節以上ならカーブの -2〜-9 dB の所なので「吸い込んで無音」になる。swell 1.5 のときは -1〜-3 dB)。
#### リバースシンバルの膨らみの形 (感想 2026-12)

感想: 「リバースシンバル、前半もう少し小さくして中盤はもう少しなだらかに大きく鳴って欲しいかも。」 swell 1.5 (x^1.5) は dB で見ると頭で急に
立ち上がる形 (log の形) で、全長の 20% の点で既に -25 dB、半分で -12 dB と前半から聞こえていた。`sound.rs` の `REV_SWELL` を 1.5 → 3 に
(音源 `synth.rs` は変えない。手書きの譜面の `swell` もそのまま)。前半はほぼ聞こえない所 (30% で -34 dB) から始まり、40〜100% は
1 点あたり 6 → 3 dB となめらかに増え、最後の 2 割で最大に届く。ピークの大きさ・終わりの位置 (小節頭で切れる)・EQ は変わらない。

**計測** (`cargo test --release reverse_ends_on_bar -- --nocapture`。`reverse: true, decay: 3` のクラッシュ (basic キット)、145 BPM。全長を 10 等分した
各点で終わる 20 ms の大きさ、最大との差 dB。前 (swell 1.5) → 後 (swell 3)):

| 長さ | 10% | 20% | 30% | 40% | 50% | 60% | 70% | 80% | 90% | 100% |
|---|---|---|---|---|---|---|---|---|---|---|
| 2 拍 | -33.2 → -64.3 | -23.3 → -44.8 | -17.7 → -33.7 | -13.2 → -25.3 | -9.7 → -18.9 | -7.2 → -14.0 | -5.1 → -9.8 | -3.1 → -6.0 | -1.4 → -2.8 | 0 → 0 |
| 1 小節 | -34.0 → -64.7 | -23.7 → -45.0 | -18.1 → -34.0 | -13.7 → -25.8 | -10.8 → -19.9 | -8.1 → -14.8 | -5.5 → -10.1 | -3.3 → -6.2 | -1.4 → -2.8 | 0 → 0 |
| 2 小節 | -34.6 → -64.9 | -24.9 → -46.0 | -19.0 → -34.8 | -14.9 → -26.9 | -11.6 → -20.6 | -8.4 → -15.1 | -5.8 → -10.5 | -3.9 → -6.8 | -1.5 → -2.9 | 0 → 0 |
| 4 小節 | -35.4 → -65.6 | -25.6 → -46.7 | -19.6 → -35.4 | -15.4 → -27.4 | -12.1 → -21.1 | -9.0 → -15.7 | -6.5 → -11.2 | -3.9 → -6.9 | -2.0 → -3.4 | 0 → 0 |

曲全体の RMS / peak は trance seed 1・3、house seed 3 で前後とも同じ (-15.04 / -14.35 / -14.97 dBFS、peak -1.00 dBFS)。前半が小さくなった分、
リバースシンバルの高域の総量は減る (EQ のブーストは無い)。テスト `reverse_ends_on_bar`: 2 拍〜4 小節のどれも 30% の点が -20 dB 以下、単調に増え、
-30 dB より上では隣り合う点の差が 8 dB 以内、80% の点が -10 dB 以上 (swell 1.5 は 30% の点が -17.7〜-19.6 dB で落ちる)。
聴く場所: trance seed 3 の 41 小節の頭へ向けた 4 小節 (37〜40 小節)、trance seed 1 の 25・57・73 小節の頭へ向けた 2 小節、house seed 3 の 41 小節の頭へ向けた 2 小節。

2026-12 からオーケストラヒットはサビの途中の 8 小節フレーズの頭にも置く (上の表の orch は旧版の数。今は 25 曲で 132 = セクション頭 116 +
フレーズ頭 16)。キメの 3+3+2 とリフの 4 拍目の合いの手は変わり目の FX ではないので、この表と `transition_fx_variety` では数えない
(「オーケストラヒット」)。

### ベースのリズムパターン (`crates/compose-std/src/compose/rhythm.rs`)

1 小節・16 分グリッドのパターン (`follow: root`)。`x` = 発音、`8` = オクターブ上、`5` = 5 度、`g` = ゴーストノート (弱い音)。

| 名前 | リズム (16 分) | 音高 | キックと重なる | 主に |
|---|---|---|---|---|
| `bass_off` | `..1...1...1...1.` | ルート | × | 全ダンス (ヴァース) |
| `bass_roll` | `.111.111.111.111` (2・3 発目を弱く) | ルート | × | トランス |
| `bass_roll16` | `1111111111111111` | ルート | ○ | トランス |
| `bass_gallop16` | `..11..11..11..11` | ルート | × | トランス・EDM・ハウス系のイントロ |
| `bass_off16` | `..1...11..1...11` (8 分裏と裏の 16 分 2 つの交互) | ルート | × | ハウス・ディープハウス・トランス・テクノ (イントロ・ヴァース・ドロップ) |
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
| house | house / off / tresillo / funk / pump / acid / off16 | off / tresillo / funk / off16 |
| trance | roll ×2 / off / roll16 / gallop16 / acid / off16 | off / gallop16 / off16 |
| edm | off / electro / sus / dot8 / dot4 / gallop16 | off / dot8 / dot4 / gallop16 |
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
をずらす)。乱数はトラックのシードと発音の通し番号から引くので、ブロックサイズに依らず決定的。棒の低い順に左から右へ
振る (以前は ±0.7、今は両端を振り切る)。`reverse: true` ではステレオのまま音長ぶんを合成して後ろから読む。ナイキストの 0.42 倍を超えるモードは鳴らさない。
粒は 8 ms かけて立ち上げ、強さは演奏順の中ほどを山に両端を 1/4 (-12 dB) に、間隔は両端で広く中ほどで詰める (下の「ウインドチャイムのなだらかさと残響」)。

#### 単体の計測 (`cargo test --release -- --ignored instrument_report --nocapture`)

フレーズ `1:8 3 5 8 5 3 1:4 | [1 3 5]:1` (A3 マイナー、145 BPM、volume 0.25) を単体で描画。重心はスペクトル重心の近似 (5 帯域の中心の
エネルギー重み付き幾何平均)、-20 dB は C4 の全音符 1 つがピークから -20 dB に落ちるまで (全音符の長さ 1.65 秒で打ち切り)。

| preset | RMS (比べる既存) | 帯域 <120 / 500 / 2k / 8k / > (dB) | 重心 | -20 dB |
|---|---|---|---|---|
| `rhodes` | -20.0 (fm_epiano -21.2) | -26 / -2 / -8 / -10 / -19 | 455 Hz | 1.71 秒 |
| `wurli` | -22.3 (fm_epiano -21.2) | -34 / -6 / -1 / -15 / -39 | 759 Hz | 1.69 秒 |
| `grand_piano` | -24.1 (house_piano -22.0) | -26 / -3 / -3 / -12 / -25 | 581 Hz | 1.67 秒 |
| `soft_piano` | -23.8 (fm_epiano -21.2) | -26 / -3 / -4 / -13 / -30 | 516 Hz | 1.69 秒 |
| `string_stac` | -35.8 (stab -31.4) | -26 / -4 / -3 / -11 / -25 | 612 Hz | 0.09 秒 |
| `string_legato` | -20.9 (string_pad -21.5) | -27 / -2 / -4 / -12 / -29 | 490 Hz | 1.63 秒 |
| `string_pizz` | -39.4 (pluck -33.6) | -11 / -8 / -4 / -4 / -18 | 1141 Hz | 0.23 秒 |
| `string_trem` | -21.2 (string_pad -21.5) | -27 / -2 / -4 / -13 / -30 | 488 Hz | 1.47 秒 |
| `gtr_power` | -30.7 (ks_pluck -29.0) | -15 / -6 / -3 / -6 / -19 | 977 Hz | 1.68 秒 |
| `gtr_mute` | -38.2 (pluck -33.6) | -7 / -2 / -9 / -13 / -29 | 261 Hz | 0.11 秒 |
| `gtr_lead` | -33.3 (ks_pluck -29.0) | -12 / -9 / -3 / -5 / -19 | 1141 Hz | 1.68 秒 |
| `gtr_clean` | -34.6 (ks_pluck -29.0) | -11 / -11 / -4 / -4 / -14 | 1376 Hz | 0.50 秒 |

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
| 変わり目 (chiptune 以外) | ブレイクの頭から 0.75 拍の下降 (trance 50% / house 35% / euro 30% / EDM 20%)、落ちサビの頭に向けて 0.75 拍の上昇 (trance 60% / euro 50% / house 45% / EDM 30%)、ブリッジの頭に向けて上昇 (25%)。キメの直後は上昇を置かない | `chime_down`、`chime_up` |

チェーンにリバーブは足していない (1 曲のリバーブの本数を増やさない)。例外はウインドチャイム (感想を受けて残響を足した。下の「ウインドチャイムのなだらかさと残響」)。差し替えた keys / vox は元のチェーン (ホール) のまま。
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
| house | chime_up / chime_down | 1 / 11 | -31.8 / -33.4 (以前 -29.8 / -32.6) | crash -30.9 / -30.8 |
| trance | keys = soft_piano | 11 | -23.2 | keys -20.7 |
| trance | vox = string_legato | 12 | -26.2 | vox -26.8 |
| trance | pizz | 6 | -34.1 | arp -34.4 |
| trance | str = string_trem | 10 | -25.8 | pad -22.6 |
| trance | chime_up / chime_down | 4 / 4 | -27.8 / -30.6 (以前 -27.1 / -29.7) | crash -30.3 / -30.4 |
| EDM | keys = grand_piano | 10 | -23.6 | keys -22.0 |
| EDM | gtr (パワーコード) | 7 | -29.6 | chords -31.6 |
| EDM | chime_up / chime_down | 2 / 6 | -31.3 / -34.7 (以前 -29.6 / -32.7) | crash -29.1 / -29.8 |
| euro-beat | gtr (ミュート) / gtr2 (パワーコード) | 11 / 11 | -33.7 / -32.4 | chords -31.5 |
| euro-beat | gtr_lead | 8 | -30.1 | lead -26.0 |
| euro-beat | str = string_stac | 9 | -33.8 | chords -31.7 |
| euro-beat | pno / keys = grand_piano | 10 / 2 | -31.0 / -21.9 | chords -31.6 / keys -19.3 |
| euro-beat | chime_up | 8 | -33.8 (以前 -31.6) | crash -35.2 |

euro-beat の keys は落ちサビのある曲にしか無い (25 曲中 9 曲) ので、グランドピアノ風は 2 曲。B メロの刻み (`pno`) で 10 曲に出る。
チャイムの行だけ、下の「ウインドチャイムのなだらかさと残響」の後に測り直した (使用数はその後の構成の変更で以前の表と違う。括弧内は以前の表の値)。

#### ウインドチャイムのなだらかさと残響 (感想 2026-12)

感想: 「ウインドチャームはもう少しなだらかに鳴らしたい。残響音もあるともっと良いと思う。」と、配信での「ベル系の高音が耳に痛い」。

- **音源** (`synth.rs` の `chime_setup` / `chime_tick`。`kind: wind_chime` を使う譜面すべてに効く):
  - 粒の立ち上がり: 打った瞬間にモードの最大振幅で始まっていた (1 ms 以内) のを、8 ms の直線で上げる (柔らかいマレット)
  - 強さの山: 演奏順の位置 u (0〜1) で 0.25 + 0.75 sin(πu) 倍 (中ほどが最大、最初と最後の粒は -12 dB)。以前はどの粒も同じ強さ (ばらつきだけ)
  - 粒の間隔: 時刻を u + 0.35 sin(2πu) / 2π に写す (間隔は両端で 1.35 倍、中ほどで 0.65 倍に、なめらかに変わる)。時刻の揺れは間隔の 0.45 → 0.2 倍
  - 山にした分 (平均 0.73 倍) を 1.3 倍で補う。中ほどの粒 (中央寄りの棒) が大きくなり左右の広がりが減る (相関 0.86 → 0.94) ので、パンを ±0.7 から
    両端を振り切る (±1.05 で頭打ち) に広げた (相関 0.86〜0.88)
- **チェーン** (`sound.rs` の `chime_up` / `chime_down`): `eq` (hp 1.2 kHz に lp 6 kHz と 5 kHz を中心に -6 dB (Q 0.7) を足す) →
  `reverb` (size 0.8、damp 0.5、mix 0.4、predelay 20 ms、lowcut 1.5 kHz。以前のディレイ (0.5 拍、帰還 0.3) の代わり) → `width` 1.5。
  プリセットは `tone` 0.3 (上のモードを既定の 6 割) と、高さを 4 半音下げた (house -6 / trance -4 / EDM -2 / techno -9 / deep house -8 / euro -1。一番高い棒の基音が 4〜6 kHz)
- **次のセクションの頭**: 上昇は最後の粒がセクションの頭に来る。リバーブを足しても頭の 2 拍目は以前より小さい (下の表の「次の頭」。山の形で最後の粒が小さく
  なった分)。下降はブレイクの頭から 2 小節で、ブレイクは 8 小節以上なので 8 小節後には残っていない (-168 dB 以下)。ギャップの小節では 3.7 節
  (docs/structure.md) と同じくリバーブの size を下げてドロップの頭で尾を消す

**計測** (`cargo test --release wind_chime_is_smooth -- --nocapture`。曲の中のチャイムを 1 回、そのトラックだけ (チェーン込み・マスター素通し) で描画。
粒の頭 = 最初の粒の 1 ms パワーが最大に届くまで、最初 / 最後の粒 = 頭 / 終わりの 20 ms の全体の最大との差、-6 dB まで = 鳴り始めから最大の -6 dB に
届くまで、-20 / -60 dB = 音長の終わり (最後の粒) から最大の -20 / -60 dB に落ちるまで (括弧は残響を外した描画)、残響の寄与 = 終わりの 0.3〜1.5 秒後の
大きさの残響あり − なし、次の頭 = 上昇の終わり (セクションの頭) の 1 拍後から 1 拍、4 kHz 以上 / 3〜8 kHz = 鳴り始めから終わりの 1 秒後までの
エネルギーの全体比 dB。前 → 後):

| 曲 | 粒の頭 ms | 最初の粒 dB | -6 dB まで 拍 | 最後の粒 dB | -20 dB 秒 | -60 dB 秒 (残響なし) | 残響の寄与 dB | 次の頭 dB | 4 kHz 以上 dB | 3〜8 kHz dB | RMS dBFS |
|---|---|---|---|---|---|---|---|---|---|---|---|
| house 7 上昇 | 1 → 8 | -2.5 → -17.6 | 0.01 → 1.17 | -0.2 → -5.1 | 0.83 → 0.81 | 2.43 (2.39) → 3.19 (2.33) | +0.6 → +7.8 | -16.4 → -17.5 | -4.1 → -8.7 | -3.1 → -5.0 | -33.8 → -35.7 |
| house 1 下降 | 0 → 7 | -0.7 → -19.0 | 0.00 → 3.08 | -1.7 → -11.3 | 0.62 → 0.78 | 3.20 (3.26) → 3.00 (2.70) | -0.7 → +11.0 | | -3.9 → -8.9 | -3.0 → -5.2 | -35.7 → -36.4 |
| techno 1 上昇 | 1 → 8 | -3.0 → -19.0 | 0.00 → 1.37 | +0.1 → -3.7 | 1.14 → 1.10 | 3.44 (3.44) → 3.84 (3.40) | +0.2 → +4.7 | -11.7 → -13.6 | -6.4 → -13.2 | -4.9 → -9.3 | -34.2 → -35.0 |
| techno 3 下降 | 1 → 8 | -0.2 → -17.0 | 0.00 → 3.18 | -1.7 → -10.8 | 0.74 → 0.44 | 3.96 (3.96) → 3.64 (3.34) | +0.0 → +5.6 | | -6.4 → -12.1 | -4.8 → -8.6 | -36.0 → -37.0 |
| trance 3 上昇 | 1 → 8 | -4.0 → -18.5 | 0.00 → 1.43 | +0.1 → -4.2 | 1.02 → 0.98 | 3.38 (3.38) → 3.70 (3.42) | +0.0 → +5.6 | -12.2 → -14.5 | -2.6 → -6.2 | -2.5 → -3.6 | -30.8 → -34.1 |
| trance 4 下降 | 1 → 7 | -2.1 → -24.5 | 0.00 → 3.13 | -0.7 → -9.0 | 0.86 → 0.68 | 4.02 (4.02) → 3.82 (3.62) | -0.1 → +6.3 | | -2.4 → -6.7 | -2.4 → -3.7 | -32.8 → -33.3 |
| EDM 20 上昇 | 1 → 8 | -2.5 → -15.5 | 0.00 → 0.95 | -1.2 → -10.2 | 0.62 → 0.32 | 1.90 (1.86) → 2.02 (1.68) | +1.0 → +4.4 | -20.7 → -29.2 | -2.0 → -4.8 | -2.7 → -2.7 | -33.7 → -36.5 |
| EDM 1 下降 | 0 → 7 | -1.3 → -21.8 | 0.00 → 2.79 | -0.4 → -11.4 | 0.66 → 0.32 | 2.88 (2.82) → 2.40 (2.44) | +1.2 → +1.0 | | -1.8 → -4.2 | -2.5 → -2.2 | -35.7 → -38.3 |
| euro 1 上昇 | 1 → 8 | -2.9 → -18.2 | 0.00 → 1.29 | -0.3 → -7.3 | 0.58 → 0.40 | 1.74 (1.72) → 2.22 (1.58) | +0.5 → +7.2 | -18.4 → -24.4 | -2.1 → -4.7 | -2.3 → -2.3 | -35.7 → -37.6 |

(以前の「残響の寄与」はディレイの分。ユーロビートは下降を使う曲が無い。後から入ったディープハウスは改善後だけ: seed 4 上昇 粒の頭 8 ms・最初の粒 -17.6 dB・残響の寄与 +1.8 dB・次の頭 -16.4 dB・4 kHz 以上 -10.8 dB、seed 1 下降 -16.8 dB・+5.8 dB・-11.2 dB。) 3〜8 kHz の割合は EDM・ユーロビートで変わらないが、これは棒の基音の大半が
この帯域にあるため。帯域の絶対量 (RMS + 割合) は EDM 下降 -38.2 → -40.5、ユーロビート上昇 -38.0 → -39.9、トランス上昇 -33.3 → -37.7 dB。
-20 dB までの時間が短くなった曲があるのは、最後の粒が小さくなって最大 (中ほど) から測る -20 dB に早く届くため。EDM の下降は棒が高く
(1.4〜6.4 kHz) 減衰が速いので残響の寄与が小さい (+1.0 dB)。

テスト `wind_chime_is_smooth`: 上の 9 例すべてで粒の頭 4 ms 以上、最初の粒 -10 dB 以下、-6 dB まで 0.5 拍以上、最後の粒 -3 dB 以下、残響の寄与 +0.5 dB 以上・
-60 dB までが残響なしより短くない、上昇の次の頭 -12 dB 以下、4 kHz 以上 -4 dB 以下。`instrument_presets_sane` の単体 4 通りは RMS -30.9〜-32.8 dB
(crash -31.4)、左右の相関 0.69〜0.88。`sound_chains` のリバーブの本数 (3〜7 本) はチャイムのリバーブを数えない (変わり目に 1 回鳴るだけ)。
効果が出る曲: trance seed 4 の 81〜82 小節の下降 (ブレイクの頭)、house seed 1 の 41・73 小節からの下降、trance seed 3 の 56・64 小節の上昇 (57・65 小節の頭へ)。

#### ウインドチャイムの鳴り始めと残響の長さ (感想 2026-12、2 回目)

感想: 「ウインドチャームは 0.5 拍以内に鳴らし始めて残響音を 1 小節分ほど響かせる方が良さそう。」上の変更で粒の連なりを音長 (下降 8 拍・
上昇 4 拍) いっぱいに広げ、強さを中ほどの山にしたため、最大の -6 dB に届くまで 0.95〜3.3 拍かかっていた。

- **粒を鳴らす長さ** (`transition.rs` の `CHIME_BEATS`): 下降・上昇とも 0.75 拍 (上昇はセクションの頭の 0.75 拍前から頭まで、下降は頭から)。
  粒の数・音域・山の形・パン・8 ms の立ち上がり (なだらかさ) はそのまま。間隔は 16 粒・154 BPM で約 20〜26 ms
- **余韻** (`sound.rs` の `chime_up` / `chime_down` の `decay`): 120 BPM での値 (house 1.0 / trance 1.1 / EDM 0.9 / techno 1.0 / deep house 1.1 /
  dubstep 1.0 / euro 0.9) を 120 / BPM 倍して 2 桁に丸める。以前は秒で固定 (trance 1.4・techno 1.2・deep house / dubstep 1.3・euro 0.8) で、
  遅い曲・長い余韻のジャンルほど尾が長かった。尾の大半は粒そのものの減衰なので、これで尾の長さが小節に揃う。リバーブ・EQ は変えない
- 尾は次のセクションの頭に掛かる (上昇の次の頭の 2 拍目は最大の -9.8〜-15.0 dB。以前は粒が小さく終わる山の形で -13.6〜-29.2 dB)。
  チャイムのトラックの音量は変えていないので、1 回の RMS は以前と ±2 dB 以内

**計測** (`wind_chime_is_smooth --nocapture` の 1 行目。チャイムを 1 回、そのトラックだけで描画した 10 ms ごとの包絡。-6 dB まで = 鳴り始め
(ノートオン) から最大の -6 dB に届くまで、最大 = 最大の位置、-20 / -40 dB = 粒の終わり (音長の終わり) から最大の -20 / -40 dB に落ちるまで。前 → 後):

| 曲 | BPM | -6 dB まで 拍 | 最大 拍 | -20 dB 小節 | -40 dB 小節 |
|---|---|---|---|---|---|
| deep house 4 上昇 | 120 | 1.22 → 0.32 | 2.00 → 0.80 | 0.50 → 0.71 | 1.19 → 1.30 |
| deep house 1 下降 | 120 | 2.46 → 0.32 | 4.06 → 0.42 | 0.27 → 0.72 | 1.19 → 1.22 |
| house 7 上昇 | 124 | 1.18 → 0.29 | 3.12 → 0.50 | 0.42 → 0.69 | 1.09 → 1.35 |
| house 1 下降 | 125 | 3.08 → 0.29 | 4.00 → 0.60 | 0.39 → 0.73 | 1.06 → 1.18 |
| techno 1 上昇 | 132 | 1.39 → 0.35 | 2.27 → 0.70 | 0.60 → 0.64 | 1.26 → 1.19 |
| techno 3 下降 | 127 | 3.17 → 0.28 | 5.46 → 0.74 | 0.23 → 0.82 | 1.14 → 1.29 |
| EDM 20 上昇 | 127 | 0.95 → 0.25 | 1.91 → 0.80 | 0.17 → 0.46 | 0.54 → 0.97 |
| EDM 1 下降 | 128 | 2.79 → 0.36 | 5.44 → 0.66 | 0.17 → 0.61 | 0.59 → 1.18 |
| trance 3 上昇 | 138 | 1.45 → 0.30 | 2.62 → 0.87 | 0.56 → 0.54 | 1.28 → 1.14 |
| trance 4 下降 | 138 | 3.13 → 0.32 | 5.27 → 0.92 | 0.36 → 0.81 | 1.33 → 1.31 |
| dubstep 5 上昇 | 141 | 1.53 → 0.31 | 2.80 → 0.92 | 0.64 → 0.64 | 1.31 → 1.19 |
| dubstep 3 下降 | 141 | 3.34 → 0.31 | 3.90 → 0.66 | 0.12 → 0.51 | 1.11 → 1.11 |
| euro 1 上昇 | 154 | 1.05 → 0.31 | 2.28 → 0.85 | 0.26 → 0.49 | 0.84 → 1.11 |

以前の -40 dB までの小節数が短く見えるのは、粒を長く広げて最大が粒の途中にあり、粒の終わりの時点で既に減衰が進んでいたため (鳴り始めからの
長さは以前の方がずっと長い)。なだらかさの指標は保った: 粒の頭 7〜8 ms、最初の粒 -17.2〜-25.4 dB、残響の寄与 +4.0〜+11.2 dB、4 kHz 以上 -4.2〜-13.6 dB。
最後の粒は最大の -0.1〜-1.8 dB (粒が短い間に重なって最大が最後の方に来る。粒の終わりからはなめらかに減衰する)。曲全体の RMS / peak は
house 1・trance 4・techno 1・euro-beat 1 で前後とも同じ (-16.51 / -15.63 / -15.48 / -15.41 dBFS、peak -1.00 dBFS)。

テスト `wind_chime_is_smooth`: 上の 13 例すべてで -6 dB まで 0.5 拍以内、粒の終わりから -40 dB まで 0.75〜1.5 小節、粒の頭 4 ms 以上、最初の粒 -10 dB 以下、
残響の寄与 +0.5 dB 以上・-60 dB までが残響なしより短くない、上昇の次の頭 -8 dB 以下、4 kHz 以上 -4 dB 以下 (上の節の「-6 dB まで 0.5 拍以上」
「最後の粒 -3 dB 以下」「次の頭 -12 dB 以下」は外した)。粒の頭は最初の 20 ms で測る (以前は 40 ms。粒の間隔が詰まり、次の粒が窓に入るため)。
聴く場所: house seed 1 の 41・73 小節の頭の下降、trance seed 4 の 81 小節の頭の下降、techno seed 1 の 65 小節の頭に向けた上昇 (64 小節の 4 拍目)、
euro-beat seed 1 の 89 小節の頭に向けた上昇。

### ステレオの広がり (パンの配置。`sound::stereo`・`sound::place`)

感想「パンをもう少し大袈裟に左右に振って音空間を広く使って欲しい」への対応。トラック名ごとに
パン・ステレオ幅を決める。幅と動きのあるパンは音作りの後 (`stereo`)、固定のパンはジャンルの調整 (`Hooks::mixed`) の後 (`place`。トラックと配置が出そろってから)。乱数は別系列 ("stereo") で、左右の入れ替え (`s = ±1`) だけを引く。手書きの譜面は変わらない
(プリセットの変更はピアノ / Rhodes のキートラッキングのパンだけで、既存の手書き譜面はこれらを使っていない)。

パンは描画側の balance (パン p で反対側を 1 − |p| 倍、同じ側はそのまま) なので、p = 0.6 で反対側が −8 dB。

今の値 (追加の感想「M/S 処理を入れる代わりに左右にパンを振るのを強めにして欲しい」で強めた。経緯は下の「パンを強める」。s は曲ごとの ±1。
「相手なし」は、逆の側の相手がその区間の半分以上で鳴っていないときの値):

| 置き場所 | トラック | 値 (相手なし) |
|---|---|---|
| 中央 (モノラルで消えない主要パート・低域) | kick・bass・clap・snare・lead (チップの tri も)・歌・主役のリフ・ブレイクビーツのループ・インパクト | パン 0。kick・bass・lead・tri は notepan / width / haas / autopan も付けない (テスト) |
| 打楽器の組 | hat・rim ↔ ohat・shaker・ride・crash | 0.75 (0.55)・0.6 (0.4) ↔ −0.75 (−0.5)・−0.9 (−0.7)・−0.6 (−0.3)・−0.5 (−0.15) |
| 上物の組 | lead2・stab_loop・arp (notepan の無いもの)・pad2 ↔ chords・keys・orch | 0.8 (0.6)・0.6 (0.25)・0.6 (0.35)・0.5 (0.2) ↔ −0.5 (−0.2)・−0.6・−0.75 (−0.55) |
| | 主旋律の重ね lead_oct ↔ lead_dbl (芯の lead は中央) | 0.45 (0.2) ↔ −0.45 (−0.2) |
| | gtr2 ↔ gtr・gtr_lead (ユーロビート) | 0.8 (0.65) ↔ −0.8 (−0.65)・−0.6 (−0.4)。相手のいない gtr は 0.6 (0.4) と左右逆相のコーラス (mix 0.5) |
| | ep・pno ↔ str | 0.6 (0.45) ↔ −0.65 (−0.5) (str は width 1.5 も) |
| | ジャンル専用: stab_loop_up・stab_pluck・stab・sparkle・zap ↔ stab_growl・rave・drip・siren・acid_echo | 0.75 (0.6)・0.75 (0.5)・0.6 (0.3)・0.75 (0.4)・0.8 (0.6) ↔ −0.55 (−0.35)・−0.6 (−0.3)・−0.7 (−0.5)・−0.6 (−0.4)・−0.5 (−0.3) |
| 控えめ・中央に残す主役 (`SIDES_MAX`) | chords: future-bass・french-house・trap、stab_loop: peak-time / minimal-techno / piano-house・big-room・electro-house | 大きさ 0.2 まで、0.25 まで / 0.4 まで / 中央 (big-room・electro-house は重ねの方を左右へ)。nu-disco の hat・ohat は 0.6 まで (高域の下限に余裕が無い)、deep-house の hat・ohat は 0.55・0.5 のまま (キットの組み合わせのピークに余裕が無い) |
| 1 音ごとに左右へ (notepan) | perc・arp・bongo、pizz、toms | 深さ 0.85、0.8、0.6。perc は左右交互 (前はランダムで、中央の近くに来る音が多かった) |
| 流れる (autopan) | riser / downlift / uplift / fall / rev_crash / rev_clap / chime_up / chime_down | 周期 8 拍、深さ 0.7。チャイムは粒のパンでも低い棒から高い棒へ左 → 右に流れる |
| 広げる (幅。今回は上げていない) | chords、pad・pad2・vox | width 1.6、1.7 |
| 鍵盤のキートラッキング | grand_piano / soft_piano / rhodes (プリセット) | keytrack → pan 0.15 / 0.15 / 0.1 (C2 で −0.3、C6 で +0.3。奏者から見た配置) |
| チップチューン (L / C / R) | lead・tri 中央、pulse2 0.8 s、arp −0.8 s (notepan を外す)、hat −0.5 s | |
| セクション | マスターの `width` (eq と comp の間) | ドロップ 1.35、ヴァース・ビルド・ブレイク 0.85、セットアップ・イントロ・アウトロ 1.0 (セクションの頭で切り替え、セクションの間は保つ。下の「hold の保持」) |

区間ごとの切り替え (`place`。変わる所だけパンのオートメーションを置く):

- 鍵盤は、ブレイク・落ちサビ・キックの無い区間と、主旋律の鳴らないビルドで中央 (主題を 1 人で弾く)
- 主旋律も鍵盤も歌も無い区間の chords・stab_loop は、その区間の主役なので「相手なし」の値

マスターの width は Side だけを掛けるので、中央のもの (キック・ベース) は変わらない。

#### 指標 (`cargo test --release -- --ignored stereo_report --nocapture`。`STEREO_SEEDS=1,2`、`STEREO_LAYOUT=1` でトラックごとのパン)

- **S/M**: Side (L−R)/2 と Mid (L+R)/2 のエネルギー比 (dB)。モノラルで −∞、L だけ / R だけの音で 0 dB。大きいほど広い
- **ヴァース系 / ドロップ**: 同じ S/M をヴァース・ビルド・ブレイクとドロップのセクションだけで
- **相関 <150 / 150–2k / >2k**: 帯域別の L/R の相関係数 (1 次ローパス 2 段で分ける)。150 Hz 以下は 0.9 以上を保つ (低域はモノラル)
- **L−R**: L と R の RMS の差 (dB)。曲全体と、セクション単位の絶対値の最大
- **モノラル化**: (L+R)/2 にしたときの RMS とステレオの RMS の差 (dB)。0 に近いほどモノラル互換
- **1 拍の動き**: 1 拍ごとの L−R (dB) の標準偏差。オートパン・notepan・掛け合いで大きくなる

#### 改善前後 (5 ジャンル × seed 1〜5 の平均。L−R・セクション最大・モノラル化は 5 曲の最悪値)

| ジャンル | S/M (dB) | ヴァース系 / ドロップ | 相関 <150 | 相関 150–2k | 相関 >2k | \|L−R\| 最大 | セクション最大 | モノラル化 (最悪) | 1 拍の動き |
|---|---|---|---|---|---|---|---|---|---|
| House | -8.3 → -6.8 | -7.3 / -7.8 → -6.2 / -5.6 | 1.000 → 1.000 | 0.80 → 0.75 | 0.33 → 0.14 | 0.30 → 0.34 | 1.47 → 1.39 | -0.79 → -1.17 | 0.79 → 0.81 |
| Trance | -10.5 → -8.1 | -8.7 / -10.8 → -6.9 / -7.7 | 1.000 → 0.999 | 0.88 → 0.80 | 0.42 → 0.14 | 0.13 → 0.19 | 0.79 → 1.25 | -0.61 → -1.08 | 0.45 → 0.59 |
| EDM | -9.1 → -7.3 | -7.5 / -9.1 → -6.3 / -6.8 | 0.998 → 0.996 | 0.79 → 0.71 | 0.51 → 0.34 | 0.33 → 0.38 | 1.16 → 1.22 | -0.77 → -1.10 | 0.58 → 0.71 |
| euro-beat | -11.2 → -8.0 | -10.3 / -11.1 → -7.6 / -7.5 | 1.000 → 0.999 | 0.91 → 0.81 | 0.52 → 0.19 | 0.14 → 0.19 | 1.06 → 2.02 | -0.40 → -0.85 | 0.38 → 0.53 |
| chiptune | -26.0 → -22.0 | -25.5 / -25.4 → -25.0 / -19.4 | 1.000 → 1.000 | 1.00 → 0.99 | 0.99 → 0.96 | 0.25 → 0.07 | 0.38 → 0.18 | -0.01 → -0.04 | 0.15 → 0.12 |

- 広がり (S/M) はダンス系で +1.5〜3.2 dB、チップチューンで +4 dB。2 kHz 以上の相関は 0.3〜0.5 → 0.1〜0.3 (ハット・シェイカー・
  パーカッションが左右に分かれた)。150 Hz 以下の相関は 0.993 以上のまま
- 上限はモノラル互換: モノラル化の最悪が −1.17 dB (しきい値 −1.5 dB)。これ以上パッドやコードの width を上げると
  モノラル化が −1.5 dB を超える曲が出る。ここから先を広げるなら、Side を増やすより振り分け (パン) を増やす
- ドロップは改善前はヴァース系より狭い曲が多かった (メロディ・スーパーソーが中央に集まる)。マスターの幅でドロップを広げ、
  ヴァース系を少し狭めて、改善後はドロップがヴァース系と同じか広い (トランスはまだ 0.8 dB 狭い)
- 偏り: 曲全体の L−R は ±0.4 dB 以内、セクション単位は 2.0 dB 以内 (euro-beat の落ちサビ。鍵盤を中央に寄せても、
  左右の相手が少ないため)

#### hold の保持 (セクションの頭で切り替えて、次の配置まで値を保つ)

作曲の `Builder::hold` は「その位置から値を固定する」つもりで `0=v 1=v` の 1 拍の env を置いていたが、レンダラは同じ param の
点を配置をまたいで直線で結ぶ (`render.rs` の `Lane::value`。手書き譜面の挙動なので変えない) ため、1 拍目から次の配置の最初の点まで
値が直線で動き続けていた。マスターの幅はドロップの間 1.35 から次のセクションの 0.85 へ狭まり続け (ビルドの間は逆に 0.85 から
1.35 へ広がり)、ブレイク・落ちサビの keys のパンはセクションをかけて中央から −0.55 s へ戻っていた。同じ形で、パッド・アルペジオの
フィルタ、パッドのリバーブ・幅、鍵盤のリバーブ、ビルド明けのスネア (音量・フィルタ・リバーブ)、チップチューンのデューティ比・PWM の
深さも次の配置まで動いていた。クライマックスのブロックでパッドのフィルタを 2 つ重ねて置く所 (同じ小節に 3000 と 5500) では、頭の
1 拍だけ 5500 → 3000 へ落ちる谷もあった。

作曲の最後 (`finish`) で、値が一定の env の配置 (hold とマスターの幅) を同じ param の次の配置の頭まで伸ばす (`extend_holds`)。
切り替えは次の配置の頭の手前 1/16 拍 (`HOLD_EDGE`。138 BPM で 27 ms) の直線で、幅やフィルタの瞬時の段差によるクリックを避ける
(パンは描画側でも ~5 ms で追従する)。同じ位置で後から上書きされる hold は除く。スイープ・ランプ・ディレイの「投げ」はそのまま。
回帰テストは `holds_step_at_section_heads` (譜面の点をレンダラと同じ規則で評価して、ドロップの間の幅が 1.35 のまま、中央に寄せた
keys のパンが次のセクションの頭で戻ること、一般に一定の env の後は次の配置の手前まで値が変わらないこと)。

修正の前後 (5 ジャンル × seed 1〜5 の平均。L−R・セクション最大・モノラル化は 5 曲の最悪値。修正前は main 1150b23):

| ジャンル | S/M (dB) | ヴァース系 / ドロップ | 相関 <150 | 相関 150–2k | 相関 >2k | \|L−R\| 最大 | セクション最大 | モノラル化 (最悪) | 1 拍の動き |
|---|---|---|---|---|---|---|---|---|---|
| House | -6.5 → -6.2 | -5.8 / -5.3 → -6.7 / -4.3 | 1.000 → 1.000 | 0.73 → 0.71 | 0.12 → 0.09 | 0.26 → 0.28 | 1.58 → 1.53 | -1.28 → -1.40 | 0.81 → 0.82 |
| Trance | -7.9 → -7.8 | -6.7 / -7.3 → -8.0 / -6.4 | 0.999 → 0.999 | 0.79 → 0.79 | 0.13 → 0.13 | 0.16 → 0.15 | 1.19 → 1.07 | -1.08 → -1.06 | 0.59 → 0.50 |
| EDM | -7.4 → -6.9 | -6.3 / -6.8 → -7.2 / -5.6 | 0.996 → 0.995 | 0.72 → 0.69 | 0.34 → 0.28 | 0.37 → 0.40 | 1.41 → 1.90 | -0.87 → -0.97 | 0.71 → 0.71 |
| euro-beat | -8.1 → -7.9 | -7.7 / -7.5 → -9.3 / -6.5 | 0.999 → 0.999 | 0.82 → 0.81 | 0.20 → 0.17 | 0.22 → 0.18 | 1.76 → 0.50 | -0.83 → -0.87 | 0.53 → 0.44 |
| chiptune | -22.1 → -21.8 | -25.0 / -19.4 → -26.5 / -18.5 | 1.000 → 1.000 | 0.99 → 0.99 | 0.96 → 0.96 | 0.08 → 0.07 | 0.17 → 0.17 | -0.04 → -0.04 | 0.11 → 0.12 |

- ドロップの S/M は +0.8〜1.1 dB、ヴァース系は −0.9〜1.6 dB (ビルドで幅が 1.35 へ広がっていかなくなった)。ドロップがヴァース系より
  ダンス系で 1.6〜2.8 dB 広くなった (修正前はトランス・EDM でドロップの方が狭く、House・euro-beat は差が 0.5 dB 以下)
- モノラル化の最悪は House seed 2 の −1.40 dB (しきい値 −1.5 dB) なので、ドロップの幅 1.35 はそのまま
- セクション単位の偏りは、keys がブレイク・落ちサビの間ずっと中央にいるようになって euro-beat の落ちサビが 1.76 → 0.50 dB。
  EDM は seed 3 のブレイクが 1.41 → 1.90 dB (しきい値 2.5 dB)
- 例 (trance seed 2、ドロップ 1 の 16 小節の 1 小節ごとの S/M): 修正前 −1.4 → −5.8 dB と狭まり続けた所が、修正後 −0.3〜−2.1 dB
  で保たれる。落ちサビの keys 単体の L−R は修正前 −0.1 → +6.8 dB と左へ動いていった所が、修正後 ±1.5 dB 以内

#### パンを強める (2026-12-29)

感想: 「M/S 処理を入れる代わりに左右にパンを振るのを強めにして欲しい」。幅 (`width`)・マスターは上げず、置き場所だけを変えた。

- 中央に残っていたもの: `stab_loop` (全ジャンル)、notepan の無い arp、303 の返し (`acid_echo`)、toms、rim。ほぼ中央だったもの: stab・rave・
  pad2・crash・chords。左右の入れ替え (s) に付いてこないもの: ride・sparkle・drip・zap・siren・stab_growl・stab_pluck・minimal-techno の
  perc と ohat (曲によって相手と同じ側に重なっていた)。どれも表 `SIDES` に入れ、逆の側の相手と組にした
- **音量の補い**: ここのパンは反対の側を下げるだけなので、振るほど小さくなる。補わないと 4 kHz より上が 0.5〜1.2 dB 減り、
  `master_highs` を割った。「相手なし」の値 (前のパンに近い) のときの大きさに、左右のエネルギーの合計とモノラルの和の中間で揃える
- 計測 (全ジャンルの seed 2 と、余裕の少ない 6 ジャンルの seed 1・3 の計 42 曲。前 → 後): 曲全体の S/M は −0.1〜+0.5 dB、
  1 拍の動きは detroit-techno 0.27 → 0.66 dB・acid-house 0.23 → 0.62 dB など、モノラル化の差は 0.06 dB 以内 (最悪 −1.19 dB)、ドロップの RMS の差は
  0.1 dB 以内 (minimal-techno −0.16、peak-time −0.03〜−0.32)。全体の S/M が少ししか動かないのは、パッド・キック・リードが大半を占めるため。
  変わるのは 1 つ 1 つの楽器の場所
- 曲全体の偏りが大きくなったのは peak-time seed 1 (L−R −0.50 → −0.91 dB。しきい値 ±1 dB)

#### 回帰テスト (`stereo_width_and_mono`、各ジャンル 1 曲)

S/M がダンス系 −10.5 dB 以上・チップチューン −24 dB 以上 (改善前の最も狭い曲 −12.4 / −26.8 dB)、モノラル化 −1.5 dB 以内、
150 Hz 以下の相関 0.9 以上、L−R が曲全体 ±1 dB・セクション単位 ±2.5 dB 以内、kick・bass・lead・tri がパン 0 で
ステレオの fx なし。

置き忘れは `tops_are_panned` (描画なし、各ジャンル 6 曲): 中央に置くと決めた一覧に無いトラックが中央のままなら落ちる。±0.9 より外の
片寄せも落とす。新しい名前の上物を足したら、`sound.rs` の表 `SIDES` に足すか、テストの一覧に理由と足す。

### ユーロビートのリード (厚いリード `euro_thick_lead`)

感想: 「Euro Beat はもうちょっと厚みのあるリードや主旋律にしたい。ホワイトノイズや detune, unison を掛けるといいらしい」
(従来の既定はシンセリフ用の `euro_hyper_saw`)。

#### 調査 (2026-12)

制作者本人 (Dave Rodgers、A-Beat C、SCP、Delta) が音色の設定を語った一次資料は、英語・日本語・イタリア語とも見つからなかった。
以下はフォーラム・DTM の解説・プリセットの仕様が中心 ([単] = 1 つの情報源だけ、[複] = 複数で一致)。

| 観点 | 内容 | 出典 |
|---|---|---|
| シンセ | JD-800 / JD-990 (定番のブラス「Mr. Brass」)、Nord Lead、Supernova、Triton、JV / XV、サンプラー (S5000)。Virus・JP-8000 は「使えるがトランス寄り」という声と「Virus が一番手」という声がある [単] | [KVR](https://www.kvraudio.com/forum/viewtopic.php?t=254949&start=105)、[eurobeat-prime](https://www.eurobeat-prime.com/forum/viewtopic.php?t=2032)、[Gearspace](https://gearspace.com/threads/eurobeat-edm-synths-noob-question.1069806/) |
| 波形とユニゾン | 鋸歯状波を 6〜9 本重ねる (Serum 7〜9、Massive 約 8、Vital 16 (10 本以上は差が小さい))。曲によって矩形波を足す [複]。Virus の HyperSaw は Density 最大 9、HyperSub は 1 オクターブ下の矩形波 | [中パンダイアリー](https://whitepanda924.hatenablog.com/entry/2020/04/25/203538)、[さくとく](https://sakutoku.jp/composition/eurobeat/)、[ミライスタジオ奏](https://miraistudiokanade.com/howtoeurobeat02/)、[知恵袋](https://detail.chiebukuro.yahoo.co.jp/qa/question_detail/q12230902352) |
| デチューン | 基準は狭め (Vital で 5%) で本数を多く [複]。env で鳴り始めだけデチューンを広げ、短い decay で狭める [単] | ミライスタジオ奏 |
| 抜け | 「抜けの良さは太さではなく、アタックの一瞬のピッチ変化から来る」: ピッチエンベロープを最速のアタック・短い decay・sustain 0 で上から落とす (量は 1〜4 オクターブ) [複] | [necobit](https://necobit.com/2017/03/howtomake_eurobeat_synthlead.html)、中パンダイアリー、さくとく、知恵袋 |
| オクターブ重ね・レイヤー | デチューンした層を 1 オクターブ上と下に [単]。同じフレーズを中域用 (高域を切る) と高域用 (サチュレーション) の 2 トラックで [単]。ブラス系を 1〜2 層重ねて少しポルタメント [複]。リフの隙間にベル・長音のリード、ギターは crunch | eurobeat-prime、中パンダイアリー、[ミライスタジオ奏 01](https://miraistudiokanade.com/howtoeurobeat01/) |
| ホワイトノイズ | 「聞こえるか聞こえないか」の量で常時混ぜ、EQ で高域を上げる [単]。アタックだけのノイズはユーロビートの情報源には無い (一般のレイヤーの解説で高域のきらめき用) | 知恵袋、[Hyperbits](https://hyperbits.com/blog/layering-sounds/) |
| フィルタ・エンベロープ | ローパスは開け気味 [複]。アンプは A 0・S 最大・R 最速〜短め、ゲートで後ろを短く切る (音価の 6〜7 割) [複] | ameblo (Sugano 氏の Synth1 解説)、さくとく、中パンダイアリー |
| ビブラート | 長い音だけ、遅れて掛ける (例 0.5 秒)、少量・速め [複] | ミライスタジオ奏、知恵袋 |
| fx | コーラス / ディメンション [複]、歪み・サチュレーション [複]、コンプでアタックを均す、ディレイは 8 分 / 付点 8 分のテンポ同期で量は控えめ [単]、リバーブも控えめ | さくとく、[kensukeinage](https://kensukeinage.com/synth_arr_lead/)、ミライスタジオ奏 |
| EQ | 2〜5 kHz を持ち上げる [単]、150 Hz 付近から下を切る | さくとく |
| 主旋律とリフ | サビのリフはブラス系で 16 分と付点 8 分、低音と高音を行き来する。長音のリード・対旋律は別の音色でビブラート | ミライスタジオ奏 01 / 04 |

JP-8000 の Super Saw の解析 (Adam Szabo, *How to Emulate the Super Saw*, KTH 2010。数値は論文を出典とする
[SuperCollider の実装](https://gist.github.com/audionerd/fe50790b7601cba65ddd855caffb05ad) で確認): saw × 7、
相対オフセット −0.1100 / −0.0629 / −0.0195 / 0 / +0.0199 / +0.0622 / +0.1075 (内側が中央に寄る。両端を ±1 にすると ±0.57・±0.18)、
Detune ノブは 11 次の多項式で 0.9 付近まで緩やか (最外側 ±19 セント @ 0.5、±68 @ 0.9)、Mix は中央 −0.554x + 0.998・
両脇 −0.738x² + 1.284x + 0.044、基音でハイパス、位相はランダム。実機の DSP を再構成した
[atosynth の解析 (2026)](https://atosynth.blogspot.com/2026/02/the-super-saw-code.html) では mix は線形で位相は 0 から始まる
(Szabo の曲線は後段の正規化を含めて測ったもの)。

#### 従来の音色に足りなかったもの (`euro_hyper_saw`、チェーン込み)

- 胴: saw × 7 + 1 オクターブ上の矩形波で、下の層が無い。チェーンの EQ が 250 Hz から下を切る。200 Hz〜1 kHz のエネルギー比 −5.4 dB
- 抜け: アタックのピッチの動き・デチューンの広がりが無い (フィルタエンベロープだけ)
- 本数と配分: 7 本の等間隔のデチューン (±0.24 半音) で、中央の芯が弱い (uni_mix 0.85。単体の L/R 相関 0.60、モノラル化 −0.98 dB と
  リードとしては広すぎ、曲のモノラル互換の余裕を食う)
- ノイズは常時一定 (0.08) で、アタックの息が無い

#### 厚いリード (`euro_thick_lead`) の作り

| 要素 | 値 | 根拠 |
|---|---|---|
| ユニゾン | saw × 9、detune 0.2 半音 (±20 セント)、`detune_shape: 1.45` (JP-8000 の内側に寄った配分)、uni_mix 0.75、spread 0.9 | 7〜9 本・狭めのデチューン、Szabo の配分と mix (x ≈ 0.5) |
| 胴 | 1 オクターブ下の saw (`sub: 0.45`, `sub_wave: saw`)。チェーンの EQ の hp を 150 Hz に | Virus の HyperSub、オクターブ下の層、150 Hz のハイパス |
| 輝き | 1 オクターブ上の矩形波 0.22 | オクターブ上の層 |
| 抜け | env2 (A 1 ms・D 30 ms) → ピッチ +12 半音 (頭だけ 1 オクターブ上から落とす)、→ デチューン ×2.5 (`dst: detune`) | ピッチエンベロープ、デチューンのアタック |
| ノイズ | 0.14 を 30 ms で減衰させ、30% (0.042) を持続 (`noise_floor`)。ボイスのローパスを通る | 常時の薄いノイズ + アタックの息 |
| エンベロープ | A 1 ms・D 200 ms・S 0.75・R 60 ms。フィルタ LP 5.5 kHz、+1 oct / 100 ms | A 0・S 高め・R 短め、開け気味のローパス |
| ビブラート | 5.5 Hz ±0.12 半音、0.3 秒遅れ (16 分のリフには掛からず、サビの長い音だけに掛かる) | 長い音だけに遅れて |
| チェーン | drive 2.0 / mix 0.3 (従来 2.5 / 0.45。胴を残すため浅く) → eq (hp 150、+2 dB @ 3 kHz) → 揺れ物 0.35 → サイドチェイン → ディレイ (曲ごと、付点 8 分が多い) → ホール 0.12。音量 0.17 | 歪み、2〜5 kHz、控えめなディレイ・リバーブ |

主旋律 (サビ) とリフは同じ lead トラックで、音色は同じプリセット。音価の違い (リフは 16 分が 96%、サビは 16 分が 3%) で、
遅れて掛かるビブラートはサビの長い音だけ、16 分ではピッチの落としとノイズの息が粒ごとに付く。サビの後半 (最後のサビは全体) には
従来どおり 1 オクターブ上の lead2 (euro_lead) が重なり、リフにはギターのユニゾン (1 オクターブ下、40%) が重なる。
選択は厚いリード 6/10、従来のシンセリフ用 2/10、明るい saw リード・矩形波重ね 各 1/10 (25 曲で 13 / 7 / 2 / 3)。

合成エンジンに足した機能 (どれも既定値では従来と同じ PCM): `detune_shape` (デチューンの配分)、`sub_wave` (サブオシレータの波形)、
`noise_floor` (減衰したノイズの残り)、`mods` の `dst: detune`。

#### 計測 (当時のレポート。役目が済んだので消した)

厚いリードの曲 (15 シード (SEEDS + 100〜109) のうち 9 曲) で、lead トラックを従来 (euro_hyper_saw の曲の lead: 音源・音量・チェーン) に差し替えた版と比べた
平均。単体は LEAD_PHRASE (16 分のリフ 1 小節 + A5 の全音符) をチェーン込みでソロ描画したもの。

| 指標 | 従来 | 厚いリード |
|---|---|---|
| 胴 (200 Hz〜1 kHz、全体比) | −5.4 dB | −3.2 dB |
| 輝き (2〜8 kHz、全体比) | −5.0 dB | −6.7 dB (胴が増えた分だけ比が下がる) |
| 倍音の密度 (全音符の持続部、最大 −40 dB 以上の帯域幅) | 1.63 kHz | 1.40〜2.57 kHz (平均 1.83。チェーンの揺れ物で曲ごとに違う)。プリセット単体 (fx なし、`euro_thick_lead` のテスト) は 0.70 → 1.08 kHz、胴 −4.5 → −2.9 dB |
| L/R 相関 / モノラル化 | 0.60 / −0.98 dB | 0.69 / −0.71 dB (芯を中央に残す) |
| 立ち上がり (最初の 60 ms の最大の半分まで) | 1 ms | 2 ms |
| サビでの lead − 曲全体の RMS | −10.6 dB | −10.1 dB |
| 曲全体の RMS / モノラル化 | −15.4 / −0.62 dB | 同じ (差 0.1 dB 以内 / 0.02 dB 以内) |

ユニゾンは 7 → 9 本 + サブの saw だが、16 分のリフは発音が短くボイスが重ならないので増え方は小さい。
16 分 (160 BPM で 94 ms) のリリースは 60 ms (従来 50 ms) で、ボイスは 4 (前の音の余韻は次の音と別のボイスで減衰する)。
曲全体の RMS は ユーロビート 5 曲で −15.2〜−15.5 dBFS、マスターを −6 dB にした描画のピーク (リミッタ前の目安) は従来と同じ
(seed 3 で +0.2 dB)。

#### アタックを強く・リリースを短く (`punch` の見直し、2026-12)

要望: 「(サビを 16 分の連打にするのに合わせて) 音ももう少しアタック強めのリリース短めにするとより良いかも。」。サビの主旋律を
16 分の連打にした (docs/melody.md 6.12) ので、同じ高さの粒が前の音の尾で繋がらないよう、euro のリード 4 種 (厚いリード・
シンセリフ用・明るい saw リード・矩形波重ね) に掛ける `punch` を次のように変えた (プリセット自体は手書きの譜面が使うので変えない)。

| 項目 | 前 | 後 |
|---|---|---|
| アンプ | A 1 ms・D 80 ms・S 0.45、R は音源のまま (厚いリード 60 ms・シンセリフ用 50 ms・明るい saw リード 200 ms・矩形波重ね 250 ms) | A 1 ms・D 50 ms・S 0.35、R は 40 ms まで |
| フィルタエンベロープ | +1.8 oct 以上・60 ms | +2.2 oct 以上・40 ms |
| 音量 | ×1.4 (+2.9 dB) | ×1.75 (+4.9 dB)。リリースの長かった明るい saw リード・矩形波重ねはさらに ×1.1 (+0.8 dB) |

計測 (`euro_attack_report`、40 曲の音源ごとの平均。16 分のリフ、サイドチェインなし):

| 音源 | 頭 − 胴 (dB) 前 → 後 | 立ち上がり (ms) 前 → 後 | 16 分のリフの RMS (dBFS) 前 → 後 |
|---|---|---|---|
| EuroThickLead (23 曲) | 3.59 → 4.69 | 1.0 → 0.9 | −25.1 → −25.1 |
| EuroHyperSaw (9 曲) | 3.16 → 4.30 | 0.9 → 0.8 | −24.4 → −24.3 |
| EuroLead (5 曲) | 3.71 → 5.15 | 1.1 → 0.9 | −25.7 → 約 −25.3 (×1.1 を足す前の計測 −26.1 に +0.8 dB) |
| Supersaw (3 曲) | 3.49 → 4.85 | 1.0 → 0.9 | −25.5 → 約 −25.3 (同 −26.1 に +0.8 dB) |

`euro_lead_attack` の頭 − 胴の基準を 2.5 → 3.5 dB に上げた (立ち上がり 2 ms 以内・RMS −26.5 dBFS 以上はそのまま)。`lead_stands_out` は
そのまま通る。ユーロビート 10 曲の RMS・peak は変わらない (−15.70〜−15.12 dBFS、peak −1.0)。

## ジャンル別の音源の現状と調整 (2026-12)

感想: 「House の音源がちょっと House っぽくないかも。他のジャンルも含めてどんなパラメータの音源が使われているか調査してそれっぽさを高めていきたい」。
ジャンルごとに (1) 実際に使われる音源とパラメータを棚卸しし、(2) 定番の音作りを調べ、(3) 差の大きいものから直した。

### 計測の方法 (`genre_sound_report`)

`GS_GENRE=house GS_SEEDS=25 GS_MIX=5 cargo test --release -- --ignored genre_sound_report --nocapture`。
25 曲 (SEEDS + 100〜) の各トラックを、曲の音源・チェーン・音量のまま決まったフレーズでソロ描画する (ドラムは 1 発 `x:1`、
他は TIMBRE_PARTS のフレーズ。145 BPM、サイドチェインとパンは外す、マスターは素通し)。トラック × 音源ごとに曲数と平均を出す:

- **RMS**: 描画した区間全体 (dBFS、トラックの音量込み)。**帯域**: <120 / 120–500 / 500–2k / 2k–8k / >8k Hz のエネルギー比 (dB、全体比)
- **重心**: スペクトル重心の近似 (帯域の中心の log2 をエネルギーで重み付け。>8k は 12 kHz と見なすので、ハットは 12 kHz 近くで頭打ち)
- **アタック**: 発音 (1 ms 窓でピークの -40 dB) から、最初の音 (150 ms 以内) のピークの -6 dB に達するまで
- **-20 / -40 dB**: ピークから -20 / -40 dB に落ちるまで (5 ms 窓。フレーズのものは最後の音の余韻まで含む)
- **基音**: 600 Hz のローパスの上向きのゼロ交差の間隔 (発音から 5 / 20 / 60 / 120 ms。キックのピッチの落ち方)
- **スウィング**: 16 分の裏の音の、8 分の中の位置 (%。50 = ストレート、66.7 = 3 連)
- **曲全体 / ドロップ**: GS_MIX 曲を描画した RMS・peak・帯域・モノラル化

### ハウス

#### 現状 (分岐元 0fa506f、25 曲)

音源とチェーン (`crates/compose-std/src/compose/sound.rs`、`crates/core/src/synth.rs`)。確率は曲ごとの選択、s は曲ごとの左右の入れ替え:

| トラック | 音源 (確率) | 主なパラメータ | チェーン | 音量 / パン |
|---|---|---|---|---|
| kick | kick / kit house、tune −1 / −1 / 0 / +1 | 終点 52 Hz (×tune)、掃引 ×3.5 (頭 234 Hz) を時定数 22 ms で、減衰の時定数 0.13 秒、クリック 0.7 × tone 0.5 (3 ms)、歪み 1.25 | eq (low +2 @ 80, mid −3 @ 350, hp 30)。サイドチェインの検出元 | 0.5 / 0 |
| clap | clap / kit house | バンドパス 1250 Hz (Q 0.4)、前打ち 4 (8 ms 間隔) + 主バースト、尾 0.12 秒 × 0.6 | eq (hp 200) → reverb (size 0.45, damp 0.6, mix 0.2, predelay 12) | 0.32 / 0 |
| snare (フィル・ロール) | snare / kit house、tone 0.6 | 胴 200 Hz (掃引 140 Hz / 8 ms、0.04 秒)、ノイズ (0.07 秒、HPF 2.2 kHz) | filter (hp 200、ビルドで開く) → reverb (mix 0.15) | 0.26 / 0 |
| hat | hat / kit house、tone 0.7 | ノイズ 80 % + 金属音 20 %、ハイパス約 10.2 kHz、減衰 27 ms。ヴァースは 8 分、ビルド後半・ドロップは 16 分 | eq (hp 500, high −2 @ 10k) → notepan (交互 0.25) | 0.16 / 0.55 s |
| ohat | open_hat / kit house、decay 0.5 | ハイパス約 9.6 kHz、減衰 99 ms。8 分の裏 | eq (hp 400, high −2 @ 10k) | 0.17 / −0.5 s |
| shaker | hat / kit house、tone 0.9、decay 0.4 | ハイパス約 11.6 kHz、減衰 11 ms。16 分 (`.xxx`) | eq (hp 600) → comp (kick, 3 dB) | 0.13 / −0.7 s |
| perc | コンガ (tom、165 Hz + 5 半音) / rim / cowbell 各 1/3 | 8 分の裏 (`perc_house`) | eq (hp 150) → notepan (ランダム 0.85) → delay (0.75 拍) | 0.16 / ランダム |
| bass | house_organ_bass 1/3、鋸歯状波 + sub のプラック 1/3 (acid がアシッド以外のパターンで選ばれたときもこれ)、acid (アシッドのパターンのとき) | 鋸歯状波: LP 380 Hz・reso 0.3・env +2.5 oct / 0.12 秒、sub 0.5、A 3 ms・D 0.15・S 0.5 | (drive 2 / 0.3) → eq (hp 35, mid −3 @ 300) → comp (kick、ratio 8、GR 9〜12 dB、リリース 0.35 / 0.25 拍) | 0.28〜0.3 / 0 |
| sub (40 %) | sub_bass | サイン | eq (hp 30, lp 200) → duck (kick, 0.85) | 0.24 / 0 |
| chords | house_stab (saw × 2 + 1 oct 上の矩形波、LP 1.6 kHz・env +2 oct / 0.12 秒) / house_organ / house_piano (M1 風 FM)。リードと別の鍵盤。さらに 45 % で grand_piano に差し替え | 7 和音 `[1 3 5 7]` の 16 分シンコペか 8 分裏 | eq (hp 180〜200) → 揺れ物 / tremolo → comp (5 dB) → delay (0.75 拍, 0.15) | 0.08〜0.15 / −0.2 s、width 1.6 |
| ep (45 %) / str (30 %) | rhodes / string_stac | ヴァースのコード / ドロップの 1 oct 上 | tremolo + phaser / chorus | 0.16 / 0.35 |
| pad | warm_pad / pwm_pad | | eq → 揺れ物 → reverb (size 0.78 / 0.85 / 0.92, mix 0.28) → duck (0.45) → width | 0.14 |
| lead | house_piano 2/4、house_organ 1/4、fm_bell 1/4 | | eq → tremolo / chorus → comp (3 dB) → delay → reverb (size 0.78〜0.92, mix 0.18〜0.25) | 0.14〜0.25 / 0 |
| lead2 / vox | fm_bell (全曲) / choir_pad | | | 0.09 / 0.15 |

単体の特徴量 (25 曲の平均。主なもの):

| トラック | 音源 (曲数) | RMS | 帯域 <120 / 500 / 2k / 8k / > | 重心 | アタック | -20 / -40 dB | 基音 5 / 20 / 60 / 120 ms |
|---|---|---|---|---|---|---|---|
| kick | (25) | −28.4 | −2 / −5 / −22 / −35 / −30 | 93 Hz | 0 ms | 270 / 561 ms | 184 / 122 / 66 / 52 Hz |
| clap | (25) | −42.1 | −46 / −19 / −4 / −3 / −10 | 2.5 kHz | 0 | 278 / 628 | |
| hat | (25) | −52.7 | −113 / −73 / −43 / −16 / −0 | 11.6 kHz | 0.1 | 65 / 128 | |
| ohat | (25) | −44.8 | −109 / −69 / −40 / −14 / −0 | 11.5 kHz | 0 | 228 / 457 | |
| shaker | (25) | −56.0 | −118 / −79 / −47 / −19 / −0 | 11.8 kHz | 0 | 28 / 51 | |
| bass | 鋸歯状波 (17) | −23.6 | −4 / −3 / −11 / −23 / −42 | 161 Hz | 14 | | |
| bass | house_organ_bass (5) | −24.4 | −4 / −3 / −18 / −29 / −49 | 137 Hz | 1.2 | | |
| bass | acid (3) | −20.8 | −4 / −4 / −9 / −17 / −30 | 178 Hz | 12 | | |
| chords | grand_piano 8 / house_organ 6 / house_piano 6 / house_stab 5 | −30〜−41 | | 0.6〜1.2 kHz | 1〜4 | | |
| lead | house_piano 11 / house_organ 9 / fm_bell 5 | −21〜−26 | | 1.0〜4.6 kHz | | 2.3〜2.6 秒 (フレーズの最後まで) | |

スウィングは全トラック 50 % (ストレート)。曲全体 (5 曲): RMS −15.1〜−16.0 dBFS、ドロップの帯域の平均 −4.2 / −6.3 / −5.8 / −10.4 / −16.2 dB、
モノラル化の最悪 −1.40 dB (seed 2)。

#### 調査 (出典)

| 観点 | 内容 | 出典 |
|---|---|---|
| 909 のキック | 鋸歯状波を波形整形でほぼサインにし、ピッチ EG で下げる + LPF のノイズと短いパルスのクリック | [SOS: Practical Bass Drum Synthesis](https://www.soundonsound.com/techniques/practical-bass-drum-synthesis) |
| | 頭 150〜250 Hz → 終点 40〜55 Hz、ピッチ EG 30〜100 ms、減衰 200〜500 ms、軽いサチュレーション。909 らしさは 808 より長いピッチ・フィルタの減衰 | [Seedj](https://www.seedj.com/learn/how-to-make-a-909-kick)、[MusicRadar](https://musicradar.com/how-to/how-to-recreate-classic-analogue-drum-sounds-in-your-daw-and-with-hardware) |
| | 90 年代 NY / NJ のハウス: 素の 909 のキックを数半音下げ、レイヤーしない。実機の長い減衰の胴は 47 Hz 付近 [単、フォーラム] | [Attack](https://www.attackmagazine.com/?p=7290)、[Gearspace](https://gearspace.com/board/electronic-music-instruments-and-electronic-music-production/376568-tunning-kick-finding-pitch-4.html) |
| 909 のハット・シンバル | 909 はハット・シンバルだけ 6 bit のサンプル、他はアナログ | [Wikipedia: TR-909](https://en.wikipedia.org/wiki/Roland_TR-909) |
| | オープンハットを全部の裏に、クローズは控えめにベロシティで揺らす。90 年代風はハットの高域を削って「濁らせる」。ディープハウスは短いオープン + ゴースト + シェイカー | [Attack (90s house)](https://www.attackmagazine.com/?p=7290)、[Attack: Dusted Deep House](https://www.attackmagazine.com/technique/beat-dissected/dusted-deep-house/) |
| スウィング | MPC: 50 % がストレート、66 % が 3 連。「54 % で 16 分がスウィングに聞こえずに緩む」。遅らせるのは 8 分の中の 2 つ目の 16 分 | [Attack: Roger Linn](https://www.attackmagazine.com/features/interview/roger-linn-swing-groove-magic-mpc-timing/) |
| | 909 のシャッフルも偶数の 16 分を遅らせる。ソフト版 TR-909 は楽器ごとに量を変えられる (キックを 0 に) | [MusicRadar: anatomy of the TR-909](https://www.musicradar.com/how-to/anatomy-of-a-roland-tr-909-the-classic-drum-machines-features-explained)、[Roland Cloud TR-909 manual](https://www.rolandcloud.com/getmedia/a88fc05f-0b9f-4ba2-8266-b2272ba31572/TR-909-Manual-E.pdf?ext=.pdf) |
| オルガンベース | M1 の Organ 2 (Robin S "Show Me Love")。再現: 三角波 + 矩形波 (+19 半音 = 5 度 + 1 oct)、LP 24 dB で約 300 Hz、短いフィルタエンベロープ、超短いノイズでキークリック | [MusicRadar: M1](https://www.musicradar.com/news/how-to-create-classic-house-sounds-with-the-korg-m1-and-when-to-use-them)、[MusicRadar: Show Me Love](https://www.musicradar.com/how-to/classic-house-organ-robin-s-show-me-love) |
| FM ベース | DX100 "Solid Bass" (アルゴリズム 2、全部サイン) / TX81Z "Lately Bass"。歯切れの良い頭はフィードバックのオペレータ、ベロシティもそこだけ。フィルタなし [単] | [matrixsynth (FS1R で Solid Bass)](https://www.matrixsynth.com/2011/03/grokking-fs1r-part-4-solid-attempt-at.html) |
| コード | M1 のピアノ (Piano 16') は「明るく安っぽい」スタブ向き。m7 を基本に 9th / 11th、ルートはベースに任せる。スタブはキックの頭を避けて裏の 16 分に。和音をサンプルして平行移動 (コードメモリー) | [MusicRadar: M1](https://www.musicradar.com/news/how-to-create-classic-house-sounds-with-the-korg-m1-and-when-to-use-them)、[Attack: deep house chords](https://www.attackmagazine.com/technique/passing-notes/passing-notes-deep-house-chords/)、[Attack: chord stabs](https://www.attackmagazine.com/technique/passing-notes/levelling-up-your-chord-stabs/) |
| 空間・バランス | クラップに lo-fi の短いリバーブ、バスにテープ系のサチュレーションと緩いコンプ。控えめなサイドチェインの例: 2:1、リリース 0.4 秒 | [Attack (90s house)](https://www.attackmagazine.com/?p=7290)、[Computer Music](https://www.pressreader.com/australia/computer-music/20170907/283622465248954) |

909 のキックの Hz・ハットの ms・ハウスのサイドチェインの dB を明記した一次資料 (Roland の仕様・開発者の発言) は見つからなかった
(上の値は教材サイト・フォーラム。ハウスの GR 2〜4 dB 程度は推定)。

#### 「らしくない」原因 (優先度順)

1. **スウィングが無い**: ハット・シェイカーの 16 分が全部ストレート (50 %)。ハウスのグルーブの要 (MPC / 909 のシャッフル 54〜58 %) が無く、トランス・EDM と同じ機械的な刻みに聞こえる
2. **ベースの音色**: 25 曲中 17 曲が鋸歯状波 + sub のフィルタプラック (トランスのローリングベースと同じ作り)。ハウスの定番のオルガンベース (M1) は 5 曲、FM ベースは無い
3. **高域の刻みが明るく細い**: ハット (重心 11.6 kHz、ハイパス 10 kHz) とシェイカー (11.8 kHz、−20 dB まで 28 ms の「チッ」) が同じ帯域の細い粒で、16 分が 2 本重なる。シェイカーが粒の擦れる音 (柔らかい立ち上がり・少し長い減衰・ハットより低い帯域) になっていない
4. **リバーブが大きい**: パッド・リードのホールが全ジャンル共通の 0.78〜0.92 (この文書の方針は「ハウスは短め」だったが、コードはジャンルで分けていなかった)
5. キック (頭 184 Hz → 120 ms で 52 Hz、−20 dB まで 270 ms) とクラップ (4 連、尾 0.12 秒) は 909 の範囲に収まっているので変えない。サイドチェイン (パッドの duck 0.45、コード 5 dB) も控えめで変えない

#### 直した内容

| 項目 | 変更 |
|---|---|
| スウィング (`sound::groove`、作曲の最後) | ハット・シェイカーの 16 分の clip を `<名前>_sw` に差し替え、8 分の中の 2 つ目の 16 分を遅らせる。量は曲ごとに 35 / 36 / 36 / 37 ÷ 128 拍 (54.7 / 56.3 / 56.3 / 57.8 %。2 進で割り切れる長さでループに誤差を溜めない)。キック・クラップ・ベース・コード・パーカッション (8 分) はストレートのまま。乱数は別系列 ("groove")。記法の拍数 (`0.28125b`) で書くので、エンジンは変えていない |
| ベース | 選択を house_organ_bass 3/7・**house_fm_bass** (新規) 3/7・鋸歯状波 1/7 に (アシッドのパターンは従来どおり acid)。オルガンベースは +19 半音の矩形波 0.14・ノイズのクリック (0.12 を 6 ms)・LP 900 Hz・D 0.2 / S 0.45 に (プリセット自体は手書きの譜面が使うので変えず、作曲の上書きで) |
| `house_fm_bass` | FM 比 1、指数 0.35 + env2 (A 1 ms・D 80 ms) 3.0 + ベロシティ 1.2 (頭だけ「ポコッ」と明るい)、sub 0.25、A 1 ms・D 0.22・S 0.3・R 40 ms (歯切れ)、LP 2.8 kHz、モノ。ユーロビートの fm_bass (指数 1・env2 4.0 / 150 ms・S 0.6、フィルタなし) より短く丸い |
| ハット | tone 0.7 → 0.45 (ハイパス約 10.2 → 8.7 kHz) + eq の lp 11 kHz (高域を削る)、音量 0.16 → 0.26 (RMS は −52.7 → −54.4 dB) |
| シェイカー | tone 0.35・decay 1.4・attack 4 ms (粒の擦れ)、eq に lp 9 kHz、音量 0.13 → 0.16 (RMS −56.0 → −57.1 dB) |
| リバーブ | ハウスのホール (パッド・リード・鍵盤) を 0.6 / 0.66 / 0.72 に (他のジャンルは 0.78 / 0.85 / 0.92 のまま。乱数の引き方は同じ) |

#### 前後 (25 曲、曲全体は 5 曲)

| 指標 | 修正前 | 修正後 |
|---|---|---|
| スウィング (hat / shaker) | 50 / 50 % | 56.4 / 56.4 % (曲ごとに 54.7〜57.8) |
| ベースの音源 | 鋸歯状波 17・オルガン 5・acid 3 | FM 12・オルガン 5・鋸歯状波 5・acid 3 |
| FM ベース (単体) | | RMS −26.0 dB、重心 211 Hz、アタック 1 ms、最初の音が −20 dB まで 146 ms |
| ハット 重心 / 帯域 2k–8k / >8k | 11.6 kHz / −16 / −0 dB | 9.7 kHz / −7 / −1 dB |
| シェイカー 重心 / アタック / −20 dB | 11.8 kHz / 0 ms / 28 ms | 9.1 kHz / 2.1 ms / 89 ms |
| リード (house_piano) の余韻 (−20 dB) | 2.6 秒 | 2.2 秒 |
| 曲全体の RMS | −15.1〜−16.0 dBFS | −15.3〜−16.4 dBFS (平均 −0.3 dB) |
| ドロップの帯域 (平均) | −4.2 / −6.3 / −5.8 / −10.4 / −16.2 | −4.1 / −6.3 / −6.0 / −10.3 / −16.2 |
| モノラル化の最悪 | −1.40 dB (seed 2) | −1.20 dB (seed 42。リバーブが短くなって Side が減った) |
| ジャンル間の距離 (timbre_report) | ベースの最小 0.34 (house-EDM) | ベースの最小 0.40 (trance-EDM)。共有 0 のまま |

回帰テスト `pianohouse_sound` (15 曲): スウィング 54〜58 % (キック・クラップ・ベースはストレート)、キックの基音 (5 ms で 120 Hz 以上、120 ms で 45〜60 Hz)
と −20 dB まで 200〜450 ms、ハットの重心 10.5 kHz 以下、シェイカーはアタック 1 ms 以上・−20 dB まで 60 ms 以上・ハットより低い重心、
ベースは鋸歯状波 3 割以下・オルガン + FM が半分以上、パッド・リードのリバーブ 0.75 以下。

#### 見送った提案

- **コードメモリー (同じボイシングの平行移動)**: `follow: chord` は和音の 3 / 5 / 7 度をダイアトニックの構成音に置き換えるので、m7 / m9 の形のまま
  平行移動する響きは出ない。ルートだけを追って半音で積むボイシングの記法が要る (作曲側の変更)
- **9th / 11th のボイシング**: スタブの和音 `[1 3 5 7]` に 9th を足すのは作曲側 (`compose/arrange.rs` の PATTERNS) の変更で、並行作業 (分数コード) と重なるので見送り
- **スタブを裏の 16 分に寄せる・クラップを数 ms 早める**: 作曲側のリズムの変更
- **lead2 が全曲 fm_bell**: 曲ごとの幅が無いが、ハウスらしさへの影響は小さいので後回し
- **909 のキット (kit house) の値の調整**: 手書きの譜面 (`examples/sunset_drive.yaml`・`genre_sounds.yaml`) が使うので変えず、トラックの上書きで調整した

### トランス

#### 現状 (分岐元 c375e44、25 曲)

| トラック | 音源 (曲数 / 25) | 主なパラメータ | チェーン | 音量 / パン |
|---|---|---|---|---|
| kick | kick / kit trance、tune 0 / −1 / −2 | 終点 44 Hz、掃引 ×5 を時定数 35 ms、減衰 0.2 秒、クリック 0.5、歪み 1.6 | eq (low +2 @ 80, mid −3 @ 350, hp 30) | 0.5 / 0 |
| clap | clap / kit trance | バンドパス 1 kHz、前打ち 33 ms、尾 0.16 秒 | eq (hp 200) → room (0.2) | 0.32 / 0 |
| snare (ビルドのロール) | snare / kit trance | 胴 190 Hz、ノイズ 0.12 秒 | filter (hp、ビルドで開く) → room | 0.26 |
| hat / ohat | kit trance、tone 0.7 / decay 0.5 | ハイパス約 10 kHz。ヴァース 8 分、ドロップ 16 分、オープンは 8 分の裏 | eq (hp 500 / 400, high −2) | 0.16 / 0.17 |
| perc | タム (ボンゴ / コンガ風、+12 / +7 半音) | 16 分の 3 発 (`perc_trance`) | eq → notepan → delay | 0.16 |
| bass | TranceRollingBass 24、Acid 1 (+ sub 40 %) | saw + sub 0.45、LP 360 Hz・env +2.2 oct / 90 ms、A 2 ms・D 0.14・S 0.4。パターンはローリング / 裏打ち / 16 分のギャロップ | drive → eq → comp (kick、GR 10〜12 dB) | 0.27 / 0 |
| chords (ドロップの 16 分ゲート `gate`) | **GatePad (素の Pad) 16**、TranceGate 9 | GatePad: saw × 5 (±0.12)・LP 3 kHz。TranceGate: saw × 5 (±0.15)・LP 3.8 kHz。どちらも R 30〜50 ms | eq (hp 250) → 揺れ物 0.6 → comp (6 dB) → width 1.5 | 0.1 / 0.13 |
| arp | TrancePluck 16、FmBell 9 | プラック: saw × 3 + 1 oct 上の矩形波、LP 700 Hz・reso 0.4・env +3.5 oct、A 1 ms・D 0.15 | eq → notepan → comp → delay (0.75 / 0.5 拍、帰還 0.4) | 0.12 |
| lead | Supersaw 16、TranceLead 9 | saw × 7 (±0.2〜0.22 半音、配分は等間隔)、LP 4.5〜4.8 kHz | presence → 揺れ物 → comp → delay (0.75 拍が半分) → hall (0.78〜0.92、mix 0.2) | 0.19〜0.2 / 0 |
| lead2 / keys / vox | TrancePluck / FmEpiano・SoftPiano / StringPad・StringLegato | | | |
| pad / pad2 | Pad・SweepPad / air・glass・choir・strings (75 %) | | hall → duck (0.6) → width | 0.14 / 0.08 |

単体 (25 曲の平均): キックは頭 213 Hz → 20 ms で 164 → 120 ms で 49 Hz、−20 dB まで 339 ms。ハットの重心 11.5 kHz。
コードのゲートの深さ (16 分のゲートで鳴るマスと休むマスの RMS の差) は 11.2〜14.4 dB。スウィングは全トラック 50 %。
曲全体 (5 曲) は RMS −15.5〜−14.3 dBFS、モノラル化の最悪 −1.02 dB。

#### 調査 (出典)

| 観点 | 内容 | 出典 |
|---|---|---|
| テンポ・形 | uplifting は 135〜142 BPM、短調が主。ビルドはスネアロール (4 分 → 16 分)・ライザー・フィルタ、ドロップ前に 1 拍の無音 | [musicproductionwiki](https://musicproductionwiki.com/articles/how-to-make-trance)、[EDMProd: build-ups](https://www.edmprod.com/ultimate-guide-build-ups/) |
| Super Saw | JP-8000 は saw 7 本。解析 (Szabo 2010 の書き起こし) では側のボイスのずれが中心からの順に ±0.0195 / 0.063 / 0.110 (× デチューン量) で、内側が中央に寄る (等間隔の 1/3・2/3・1 に対して 0.18・0.57・1)。位相はランダム | [Wikipedia: JP-8000](https://en.wikipedia.org/wiki/Roland_JP-8000)、[Szabo の係数の書き起こし (gist)](https://gist.github.com/audionerd/fe50790b7601cba65ddd855caffb05ad) [書き起こし、原典は未確認] |
| | Sylenth: 8 ボイス・デチューンは半分弱、+1 oct を重ねる。リードは帯域ごとに 3〜5 層 (それぞれハイパス) | [Attack: Sylenth supersaw](https://www.attackmagazine.com/technique/synth-secrets/sylenth-supersaw)、[musicproductionwiki](https://musicproductionwiki.com/articles/how-to-make-trance) |
| トランスゲート | 持続するパッド / supersaw をゲートで刻む (Wikipedia の例は JP-8000 の supersaw)。16 ステップのテンポ同期、立ち上がりの滑らかさは調整できる | [Wikipedia: Trance music](https://en.wikipedia.org/wiki/Trance_music)、[FL Studio: Poizone TranceGate](https://www.image-line.com/support/FLHelp/html/plugins/Poizone_TranceGate.htm)、[MusicRadar: gated sequence](https://musicradar.com/how-to/gated-sequence-synth) |
| プラック | ローパスを短い減衰・低い持続のエンベロープで弾き、ハイパス + リバーブ。付点 8 分のディレイ | [EDMProd: progressive house](https://www.edmprod.com/how-to-make-progressive-house/)、[musicproductionwiki](https://musicproductionwiki.com/articles/how-to-make-trance) |
| キック | 909 系にわずかな歪み、減衰は短すぎない。胴 50〜100 Hz、クリック 2〜5 kHz、E0〜C1 に合わせる | [MusicRadar: 26 trance tips](https://www.musicradar.com/tuition/tech/26-trance-tips-34006)、[MusicRadar: analogue kick](https://musicradar.com/how-to/make-analogue-style-kick) |
| ベース | 裏の 16 分 / 2 連の裏 / 16 分のロール。ロールはサイドチェイン必須、次のキックの前に切る。ミッドは 150 Hz から上 | [The Producer School](https://theproducerschool.com/blogs/featured-blogs/5-essential-bass-patterns-that-define-hard-house-and-trance-music)、[MusicRadar: trance bass](https://www.musicradar.com/tuition/tech/how-to-make-a-trance-bass-sound-263010) |
| 空間 | リード・パッドに長いホール (例: 3.6 秒・wet 40 %)、ディレイの帰還 40 % 前後 | [Attack: festival leads](https://www.attackmagazine.com/technique/synth-secrets/detuned-festival-leads-with-ableton-drift/) |

ゲートの ms (立ち上がり 1〜3 ms・閉じ 10〜30 ms)、プラックの減衰 (アンプ 200〜400 ms・フィルタ 150〜300 ms)、ライドの使い方は一次資料が
見つからず **推定**。

#### 「らしくない」原因 (優先度順)

1. **コードのゲートが柔らかいパッド**: 25 曲中 16 曲が素の Pad (saw × 5・±0.12・LP 3 kHz) のゲートで、トランスの定番の「supersaw を刻む」音になっていない。
   ゲートの深さも 11〜14 dB で、閉じ (リリース 30〜50 ms) と揺れ物 (フランジャーの帰還) が休むマスを埋めて刻みがぼやける
2. **supersaw のデチューンが等間隔**: リード・ゲートの 7 本が等間隔に散っていて、JP-8000 の「中央に寄った芯 + 外側の広がり」ではない
3. **プラックのアルペジオが短すぎる**: 減衰 0.15 秒・フィルタ 0.1 秒で −20 dB まで 74 ms の「チッ」。トランスのプラックの余韻 (ディレイで飛ぶ粒) が出ない
4. キック (213 → 49 Hz、339 ms)・ハット・オープンハットの裏・ロングトーンのホール・付点 8 分のディレイは定番の範囲で、変えない

#### 直した内容 (`crates/compose-std/src/compose/sound.rs`)

| 項目 | 変更 |
|---|---|
| コードの選択 | GateSaw 3/4・GatePad 1/4 (従来 1/2 ずつ) |
| GateSaw (TranceGate) | saw × 7・±0.2・`detune_shape` 1.45 (JP-8000 の配分)・LP 5 kHz、閉じ (R) 30 → 12 ms、音量 0.1 → 0.09 (明るくなった分、主役との差を保つ) |
| GatePad | 閉じ 50 → 12 ms |
| ゲートの揺れ物 | 0.6 → 0.3 (休むマスを埋めないよう) |
| リード (Supersaw / TranceLead) | `detune_shape` 1.45 (プリセットは手書きの譜面が使うので作曲の上書きで) |
| アルペジオのプラック | 減衰 0.15 → 0.25 秒、フィルタの減衰 0.1 → 0.15 秒、R 0.1 → 0.12、音量 0.12 → 0.105 (余韻が伸びた分) |

#### 前後

| 指標 | 修正前 | 修正後 |
|---|---|---|
| コードの音源 (25 曲) | Pad 16・TranceGate 9 | Pad 7・TranceGate 18 |
| ゲートの深さ (15 曲) | 11.2〜14.4 dB | 16.1〜18.5 dB |
| ゲートの重心 / >8k | 799 Hz / −26 dB | 860 Hz / −23 dB |
| プラックの −20 dB (フレーズの最後の音の余韻まで) | 74 ms | 552 ms |
| リードの −20 dB (フレーズ) | 2477 ms | 2126 ms (ずれの小さい内側のボイスが増えてうなりが減った) |
| 主役 − 伴奏 (balance_report、10 曲) | ドロップ 4.3 (最小 2.8)・ビルド 7.6・ヴァース 8.3 dB | 4.2 (2.5)・7.4・8.2 dB。ドロップで主役に最も近い伴奏は pad −8.0 のまま (chords −10.3 → −10.0) |
| 曲全体の RMS (20 曲) | −15.8〜−14.0 (平均 −14.97) dBFS | −15.8〜−14.0 (平均 −14.97) |
| peak (20 曲) | 全曲 −1.0 dBFS | −1.0 (seed 7 だけ −1.2。リミッタに届かない) |
| モノラル化の最悪 (5 曲) | −1.02 dB | −1.02 dB |
| ジャンル間の共有 (timbre_report) | 0 | 0 (コードの最小距離 0.81 House-Trance) |

回帰テスト `uplifting_sound` (15 曲): supersaw のゲートが 6 割以上・ゲートの深さ 15 dB 以上、キック (頭 150 Hz 以上、120 ms で 40〜56 Hz、−20 dB まで
280〜500 ms)、リードのユニゾン 7 本以上・ホール 0.78 以上、付点 8 分のディレイが半分以上。

#### 見送った提案

- **ドロップのクラップにスネアを重ねる**: 2・4 拍のクラップ + スネアは定番だが、スネアのトラックはビルドのロールで音量・フィルタをオートメーションしているので、
  別トラックを足す作曲側の変更になる
- **ドロップのライド (8 分の裏 / 4 分)**: 出典で確かめられず (推定)。パーカッションの候補に足すのは作曲側の変更
- **リードの層 (+1 oct・ノイズ)**: 描画負荷が増える。今の TranceLead (−1 oct の saw) で厚みは足りている

### EDM

#### 現状 (分岐元 c375e44、25 曲)

| トラック | 音源 (曲数 / 25) | 主なパラメータ | チェーン | 音量 |
|---|---|---|---|---|
| kick | kick / kit bigroom、曲の主音に tune (±6 半音) | 終点 50 Hz、掃引 ×6 を時定数 20 ms、減衰 0.24 秒、クリック 1.0、歪み 3.5 | eq | 0.5 |
| clap / snare | kit bigroom | クラップ: バンドパス 900 Hz・尾 0.2 秒。スネアはビルドのロール | room | 0.32 / 0.26 |
| hat / ohat | kit bigroom | ハイパス約 8.5 kHz | eq | 0.16 / 0.17 |
| perc | 低いタム (トライバル) 17、リム 8 | `perc_tribal` | eq → notepan → delay | 0.16 |
| bass | Growl (saw × 2 + sub、LP 450 Hz・8 分の LFO) 11、saw + drive 13、reese 1 (+ sub 40 %) | | drive → eq → comp (GR 12〜14 dB) | 0.19〜0.26 |
| chords | BigroomPluck (saw × 5・env +4.5 oct) 18、Pluck 7 | ドロップの後半 (最後のドロップは頭から) | eq → comp (9 dB) → delay → width | 0.11 / 0.13 |
| arp | Pluck (saw × 2) 25 | | | 0.12 |
| lead | **BigroomLead 16** (saw × 9 ±0.28 + 1 oct 上の矩形波、頭のピッチのダイブ +4 半音 / 70 ms、A 3 ms・S 0.8)、**FM ブラス 9** (A 20 ms・明るさの山 40 ms・ビブラート) | | drive → presence → comp (5 dB) → delay → hall | 0.16 / 0.2 |
| keys (ブレイクの主題) | FmBell 15、GrandPiano 10 (40 %) | | | 0.3 |
| lead2 / vox / pad | パルス 30 % / GlassPad / DarkPad・GlassPad | | | |

単体 (25 曲): キックは頭 303 Hz → 120 ms で 53 Hz、−20 dB まで 558 ms (長いテール)。big room のリードの重心 1.8 kHz、FM ブラスは
立ち上がり 21 ms。曲全体 (5 曲) は RMS −16.1〜−14.8 dBFS、モノラル化の最悪 −1.45 dB (seed 20261210)。

#### 調査 (出典)

| 観点 | 内容 | 出典 |
|---|---|---|
| 形 | big room は 126〜132 BPM、長いビルドとミニマルなドロップ、大きいホール、supersaw | [Wikipedia: Big room house](https://en.wikipedia.org/wiki/Big_room_house) |
| キック | 「big room のキックは音程の付いたベースを伴う」。12 半音ぶんのキックから曲のキーのものを選ぶ。60 Hz 以下の基音はベースの音として聞こえるので音程を合わせる。909 は歪みと相性が良い | [Splice: Spinnin' big room](https://splice.com/blog/spinnin-records-big-room-house/)、[Ableton: kick](https://www.ableton.com/en/blog/drop-it-kick-electronic-music/)、[Attack: big room](https://www.attackmagazine.com/technique/beat-dissected/big-room-house/) |
| ドロップのリード | 抜ける単音のリード + デチューンした saw の重ね + 1 oct 上 + リバーブの層。頭のピッチエンベロープ (decay 約 80 ms) で粒を立てる | [Splice](https://splice.com/blog/spinnin-records-big-room-house/)、[Attack: festival leads (Drift)](https://www.attackmagazine.com/technique/synth-secrets/detuned-festival-leads-with-ableton-drift/) |
| サイドチェイン | ポンピングは 4:1・速いアタック / リリース、次のキックの直前に戻す | [EDMProd: sidechain](https://www.edmprod.com/sidechain-compression/)、[EDMProd: progressive house](https://www.edmprod.com/how-to-make-progressive-house/) |
| ブレイク | 明るいピアノ (一部の音を 1 oct 上げる、ハイパス・サイドチェイン・ディレイ・リバーブ)、プラックのコード | [EDMProd: progressive house](https://www.edmprod.com/how-to-make-progressive-house/) |
| ベース | big room はドロップの低域をキックのテールが担い、ベースの処理はエレクトロハウスより少ない | [Splice](https://splice.com/blog/spinnin-records-big-room-house/)、[Wikipedia](https://en.wikipedia.org/wiki/Big_room_house) |

リードのダイブの半音数・刻みの減衰の ms、グロウルの作りは一次資料が見つからず **推定**。

#### 「らしくない」原因 (優先度順)

1. **ドロップのリードの 36 % が FM ブラス**: 立ち上がり 20 ms・ビブラート付きのブラスで、ドロップの刻みが遅れてぼやける (big room のドロップは頭の立った短い粒)
2. **big room のリードの持続が高い** (S 0.8): 頭のダイブの後もほぼ同じ大きさで伸び、粒が立たない
3. **ブレイクの主題が 6 割の曲で FM ベル** (重心 5.1 kHz): EDM のブレイクの定番のピアノは 4 割
4. キック (音程の付いた長いテール、歪み 3.5)・プラックのコード・深いサイドチェイン・トライバルのタム・スネアのビルドは定番の範囲で、変えない

#### 直した内容 (`crates/compose-std/src/compose/sound.rs`)

| 項目 | 変更 |
|---|---|
| リードの選択 | BigroomLead 3/4・FM ブラス 1/4 (従来 2/3・1/3) |
| BigroomLead | A 3 → 2 ms・D 0.3 → 0.25・S 0.8 → 0.6・R 0.2 → 0.15、音量 0.16 → 0.18 (持続の低下を戻す)。プリセットは変えず作曲の上書きで |
| FM ブラス | 立ち上がり 20 → 5 ms、明るさ (env2) の山 40 → 10 ms |
| ブレイクの鍵盤 | ピアノへの差し替え 40 → 70 %、ピアノの音量 0.3 → 0.36 (ベルより K 特性で小さく、ヴァースで主役とパッドの差が縮んだため) |

#### 前後

| 指標 | 修正前 | 修正後 |
|---|---|---|
| リードの音源 (25 曲) | BigroomLead 16・FM ブラス 9 | 20・5 |
| 鍵盤の音源 (25 曲) | FmBell 15・GrandPiano 10 | 9・16 |
| big room のリードの立ち上がり / −20 dB (フレーズ) | 2.2 ms / 2071 ms | 1.2 ms / 2094 ms |
| 主役 − 伴奏 (balance_report、10 曲) | ドロップ 8.5 (最小 4.7)・ヴァース 6.9 (1.8)・ブレイク 8.6 (4.7)・ビルド 6.3 | 8.2 (5.6)・6.5 (3.4)・9.1 (6.3)・6.3。ヴァースの 1k–5k −0.3 → −0.1 dB |
| 曲全体の RMS (20 曲) | −16.4〜−14.5 (平均 −15.65) dBFS | −16.4〜−14.5 (平均 −15.67) |
| peak (20 曲) | −1.3〜−1.0 dBFS | 全曲 −1.0 |
| モノラル化の最悪 (5 曲) | −1.45 dB | −1.38 dB |
| ジャンル間の共有 (timbre_report) | 0 | 0 (鍵盤の最小距離 0.78 EDM-ユーロビート) |

回帰テスト `bigroom_sound` (15 曲): キックは頭 200 Hz 以上・120 ms で 36〜65 Hz・−20 dB まで 450 ms 以上、big room のリードが 6 割以上、
ブレイクのピアノが半分以上。

#### 見送った提案

- **ドロップのベースをキックのテールに任せる (big room の型)**: ベースのパターン・サブの有無は作曲側の構成の変更。今はキックの長いテールの上に
  ベース (GR 12 dB 以上のサイドチェイン) が乗る。曲ごとに「ベース無しのドロップ」を選べるようにするのが次の候補
- **クラップの重ね (2〜3 枚) とスネアの層**: トランスと同じ理由 (別トラックが要る)
- **リードのダイブを深く (+12 半音など)**: 出典の値 (ピッチ 8 %・80 ms) が Drift の単位で、半音数に直せない。推定で変えるのは見送り

### チップチューン

#### 現状 (分岐元 c375e44、25 曲)

| トラック (2A03 のチャンネル) | 音源 | 主なパラメータ | チェーン | 音量 / パン |
|---|---|---|---|---|
| lead (Pulse1) | ChipLead 12 (25 %) / ChipPwmLead 13 (25 % ± LFO) | 発音数 2、A 1 ms・S 0.75、ディレイビブラート 6 Hz・0.18 秒・±0.25〜0.35 半音、半分の曲でしゃくり | crush (6〜8 bit、mix 0.35) → エコー (0.5〜0.75 拍、帰還 0.25、mix 0.18、**damp 0.5**) | 0.18 / 中央 |
| pulse2 (Pulse2) | ChipSquare 17 (50 %) / ChipDutyCycle 8 (ノートごとに 1/8 刻み) | 主題の後半でハーモニー (3 度下) / エコー (16 分 3 つ遅れ) | crush | 0.08 / 0.8 |
| arp | ChipPulse12 13 (12.5 %) / ChipPwmSweep 12 (50 → 12.5 % の段階掃引) | 16 分のアルペジオ (follow: chord) | crush (1 bit 少なく・downsample 2) | 0.07 / −0.8 |
| tri (三角波) | ChipTri (4 bit 32 段の階段波) | 発音数 1、S 0.9 (ほぼ一定の音量) | eq (hp 35) | 0.39 / 中央 |
| kick | kit chip (三角波、掃引 ×3、減衰 ×0.6) | 頭 176 Hz → 120 ms で 59 Hz、−20 dB まで 225 ms | eq | 0.45 |
| snare / hat / crash / スイープ | kit chip、LFSR ノイズ (ハットの 4 割は短周期の金属音) | ハット −20 dB まで 48 ms | | |

リバーブ・サイドチェイン・ユニゾン・2 つ目のオシレータは無し。パンは L / C / R のハード寄り。曲全体 (5 曲) は RMS −16.1〜−15.8 dBFS、
モノラル化 −0.02〜−0.04 dB。

#### 調査 (出典)

| 観点 | 内容 | 出典 |
|---|---|---|
| パルス | デューティ 12.5 / 25 / 50 / 75 % (75 % は 25 % の位相反転で同じ音)。12.5・25 % は細く鼻にかかり、50 % は太く丸い。Pulse1 が主旋律、Pulse2 がハーモニー / アルペジオ | [NESdev: APU](https://www.nesdev.org/wiki/APU)、[How NES music works](https://individuation.dev/guides/how-nes-music-works/) |
| 三角波 | 32 段の 4 bit の階段波、音量の調整は無く鳴る / 止まるだけ。同じ値のパルスより 1 oct 低くベースを担当。ピッチを落とす三角波のキックもある | [NESdev: APU](https://www.nesdev.org/wiki/APU)、[How NES music works](https://individuation.dev/guides/how-nes-music-works/) |
| ノイズ | 15 bit の LFSR、長周期 (32767) のシャー / 短周期 (93・31) の金属音、周期は 16 段。ハットは高い設定の短いバースト、スネアは低めで長め。音量は 4 bit (16 段) | [NESdev: APU Noise](https://www.nesdev.org/wiki/APU_Noise) |
| DPCM | 1 bit のデルタで 7 bit の出力を ±2 ずつ動かす。再生レートは 16 段で 4.2〜33.1 kHz。キック・スネアのサンプルに使う | [NESdev: APU DMC](https://www.nesdev.org/wiki/APU_DMC) |
| 奏法 | アルペジオ `0xy` は 1 フレーム (60 Hz) ごとに根音 → +x → +y、ビブラート `4xy`、スライド `1xx`/`2xx`/`3xx`。エコーは Pulse1 を Pulse2 に 1 行遅らせて音量 F → 3 で貼る | [Battle of the Bits: FamiTracker effects](https://battleofthebits.com/lyceum/View/FamiTracker+Effects+Commands) |
| 出力 | 同時に 5 声 (パルス 2・三角・ノイズ・DMC)、モノラル。ミキサーは非線形。実機の出力は 1 次のハイパス 90 Hz / ローパス 14 kHz だけで、波形は帯域制限の無い角張った形 | [NESdev: APU Mixer](https://www.nesdev.org/wiki/APU_Mixer) |

現代のチップチューンでのパン・リバーブの習慣を書いた出典は見つからなかった (「実機らしさならモノラル・リバーブ無し、現代風なら薄いステレオ」は **推定**)。

#### 「らしくない」原因 (優先度順)

ほとんどの制約は守れている (パルス 2 本 + 三角波 + LFSR ノイズ、デューティの使い分け、階段状の三角波、ビブラート・しゃくり・エコーのチャンネル、
リバーブとサイドチェイン無し)。残る差:

1. **キックが三角波**: ベースも三角波なので、2A03 には 1 本しかない三角波が 2 本同時に鳴る。実機ではキックは DPCM のサンプルか三角波のベースを
   一瞬止めて鳴らす
2. **リードのエコーがこもる** (damp 0.5): 実機のエコーは別のチャンネルで小さく鳴らし直すだけで、フィルタは掛からない
3. (エンジンの機能が要るもの、見送り) ノイズのチャンネルが 1 本でない (ハットとスネアが重なる)、1 フレームの高速アルペジオで和音を出していない、
   ミキサーが線形 (音量のエンベロープの 16 段は下の「音量のエンベロープの量子化」で入れた)

#### 直した内容 (`crates/compose-std/src/compose/sound.rs`)

| 項目 | 変更 |
|---|---|
| キック | チェーンの最後に crush (7 bit、3 サンプルごとのサンプルホールド = 16 kHz、補間なし) を足して DPCM のサンプル風に。キットの値は手書きの譜面が使うので変えない |
| リードのエコー | damp 0.5 → 0 (こもらせない) |

#### 前後

| 指標 | 修正前 | 修正後 |
|---|---|---|
| キック (単体、25 曲) | 帯域 −3 / −3 / −20 / −27 / −29 dB、−40 dB まで 425 ms | −3 / −3 / −20 / −26 / −29 dB、415 ms (サンプルホールドの折り返しが 2k–8k にわずかに乗る) |
| 曲全体の RMS (20 曲) | −16.2〜−15.8 (平均 −15.96) dBFS | −16.2〜−15.8 (平均 −15.96) |
| peak (20 曲) | 全曲 −1.0 dBFS | 全曲 −1.0 |
| モノラル化 (5 曲) | −0.02〜−0.04 dB | 同じ |

主役と伴奏の差はチップチューンでは下げていない (主旋律が伴奏より 12〜15 dB 大きい) ので、balance_report は変わらない。

回帰テスト `chiptune_sound` (10 曲): 音程のあるパートはパルス (三角波は tri だけ)・ユニゾン無し・2 つ目のオシレータ無し・
音量のエンベロープはパルスが `env_bits` 4 で tri が 0、リバーブ・サイドチェイン無し、
エコーはこもらせずピンポンにしない、キックは DPCM 風 (8 bit 以下・サンプルホールド 2 以上)。

#### 見送った提案 (エンジンの機能が要る)

- **ノイズのチャンネルを 1 本に (チョーク)**: スネア・クラッシュが鳴ったらハットを止める。トラック間のチョークの仕組みが要る
- **1 フレームの高速アルペジオで和音** (`0xy`、20 Hz): エンジンに `arp` (半音の固定列) はあるが、follow: chord の和音の種類 (長 / 短) に追従しない。
  和音の構成音を高速に回す記法が要る
- **非線形のミキサー** (パルス 2 本の合計が飽和する): マスターに専用の処理が要る

#### オシレータの波形の量子化 (`osc_bits`)

シンセに `osc_bits` (波形を N bit の階段にする。0 = 掛けない = 既定) を足した ([score_format.md](score_format.md) のシンセの表)。掛ける場所はオシレータの出力
(主オシレータ・osc2・サブのそれぞれ。エンベロープ・フィルタ・ノイズの前、ボイスごと)。既定の 0 は計算を通らないので、ほかのジャンルの音は
ビット単位で同じ (synthwave・uplifting・eurobeat の seed 7 を変更前後のバイナリで描画して WAV が一致)。

チップチューンには**当てていない**。音程のあるパートが 2A03 のチャンネルどおりパルス (lead・pulse2・arp・lead_alt) と三角波 (tri) だけで:

- パルスは 2 値 (直流の補正込みで 1/8 の格子に乗る) なので、量子化で変わるのは polyBLEP の縁のサンプルだけ。seed 1 の 4 パートに掛けると
  元との差は 4 bit で −62 dB・8 bit で −83 dB、8 kHz 以上のエネルギーの割合は −19.15 → −19.14 dB (4 bit)、RMS・peak は同じ。聞き分けられない
- 三角波は前から `tri4` (16 段の階段) で、すでに 4 bit。`triangle` + `osc_bits: 4` に置き換えても 17 段の格子になるだけ (差 −36 dB、
  8 kHz 以上 −19.15 → −18.84 dB、RMS −0.27 dB) で、得るものが無い

効くのは三角・のこぎり・サインなど 2 値でない波形 (例: ゲームボーイの波形メモリ風のパートを足すとき)。チップチューンの階段らしさを
さらに出すなら、音量のエンベロープを 16 段にする方が実機の差に当たる (次の節で入れた)。

#### 音量のエンベロープの量子化 (`env_bits`)

シンセに `env_bits` (音量のエンベロープを N bit の階段にする。0 = 掛けない = 既定) を足した ([score_format.md](score_format.md) のシンセの表)。掛ける場所は
ボイスごとの音量のエンベロープの値 (0〜1。ベロシティ・トラックの音量・amp の変調を掛ける前) で、`round(e · 15) / 15` (4 bit で 16 段)。
実機の音量レジスタらしく段の変わり目は均さない。既定の 0 は値をそのまま返すので、ほかのジャンルの音はビット単位で同じ
(synthwave・eurobeat の seed 7 を変更前後のバイナリ・WASM で描画して WAV が一致)。

チップチューンのパルスのプリセット (`chip_square`・`chip_lead`・`chip_pulse12`・`chip_pwm_lead`・`chip_pwm_sweep`・`chip_duty_cycle`)
を `env_bits: 4` にした。lead・pulse2・arp・lead_alt の 4 パートに掛かる。三角波 (`chip_tri`、tri のパート) は 2A03 の三角波チャンネルに
音量の制御が無い (鳴る / 止まるだけ) ので掛けない。譜面はプリセットとの差分で書くので、譜面 (ダイジェスト) は変わらない。

- 1 音の中で見える段 (seed 7 の値。指数の減衰、−35 dB までを decay の秒数とする): lead (decay 0.134 → sustain 0.75) は 15 → 11 の 4 段
  (5・17・37・91 ms)、pulse2 (0.122 → 0.6) は 15 → 9 の 6 段 (76 ms まで)、arp (0.085 → 0.5) は 15 → 8 の 7 段 (43 ms まで)、
  lead_alt (0.229 → 0.7) は 15 → 10 の 4 段。離したあとの余韻 (30〜40 ms) は 8〜11 段。どれも 16 分 (144 BPM で 104 ms) に収まるので、
  エンベロープの値は変えていない
- 段の変わり目の高域: 段の差 (1/15) はパルスの縁 (±1 の跳び) よりずっと小さく、縁に埋もれる。単音 (A4・A5・E4 の 8 分) で 8 kHz 以上の
  RMS は −0.05 / +0.20 / −0.01 dB (全体の RMS の変化と同じ分)、曲 (seed 7) で 8 kHz 以上の割合は −20.09 → −20.09 dB。均しは要らない
- 曲 (seed 7): RMS −16.05 → −16.06 dBFS、peak −1.00 → −1.00、元との差 −55 dB。持続の音量が 1/15 の格子に寄るぶん
  (0.75 → 0.733、0.5 → 0.533) パートごとに ±0.5 dB 以内で動く

### ユーロビート (リード以外)

リード (`euro_thick_lead` ほか 4 種と `punch`) は「ユーロビートのリード」「主役の聞き取りやすさ」で調整済みなので対象外。

#### 現状 (分岐元 c375e44、25 曲)

| トラック | 音源 (曲数 / 25) | 主なパラメータ | チェーン | 音量 |
|---|---|---|---|---|
| kick | kit euro、tune 0 / +1 / +2 | 終点 58 Hz、掃引 ×5 を時定数 12 ms、減衰 0.11 秒、クリック 1.2、歪み 2 | eq | 0.5 |
| snare (2・4 拍) | kit euro | 胴 230 Hz、ノイズ 0.06 秒 (HPF 2.5 kHz)、−20 dB まで 141 ms | hp → room (0.15) | 0.26 |
| hat / ohat | kit euro | C C O 休 の刻み、オープンは −20 dB まで 106 ms (16 分 1 つ) | eq | 0.16 / 0.2 |
| perc | タンバリン風のハット 21、カウベル 4 | | | 0.16 |
| bass | EuroBass (saw + 1 oct 下の矩形波、S 0.35) 12、**FmBass 13** (D 0.25・S 0.6) | 裏打ち / オクターブ / 16 分 | eq → comp | 0.28 / 0.3 |
| chords (ブラス) | EuroBrass 25 (saw × 3 + saw、フィルタ A 40 ms) | A 12 ms・D 0.25・S 0.5 | eq (+2 dB @ 1.5k) → 揺れ物 → comp (3 dB) | 0.1 |
| orch | EuroOrchHit (全曲) | 和音を複数オクターブで 1 発 | eq → comp → delay | 0.1 |
| gtr / gtr2 / gtr_lead | GtrMute・GtrPower 11、GtrLead 8 | ミュートの 8 分、サビのパワーコード | アンプ風の eq + drive | |
| str / pno / keys | StringStac 9、GrandPiano 10 (B メロの刻み)、EuroPiano 9 / GrandPiano 3 | | | |
| arp | KsPluck (ハープ) 13、三角波 12 | 1 oct 上 | | |
| pad / pad2 | StringPad 15・ChoirPad 10 / air・glass・choir・strings | | | |

単体 (25 曲): キックは頭 270 Hz → 120 ms で 62 Hz、−20 dB まで 251 ms (硬く短い)。FM ベースは立ち上がり 4.8 ms・1 フレーズの最後まで
−20 dB 1787 ms (8 分の裏が次の表まで伸びる)、EuroBass は 158 ms。ブラスの立ち上がり 9.0 ms。曲全体 (5 曲) は RMS −15.7〜−15.0 dBFS、
モノラル化 −0.36〜−0.79 dB。

#### 調査 (出典)

| 観点 | 内容 | 出典 |
|---|---|---|
| ドラム | 4 つ打ち、スネア (リム) / クラップは 2・4 拍で乾いた音、クローズは 16 分 2 つ組 (1 つ目を強く)、オープンは裏。タンバリン (サビでカウベル)、ラテン系のパーカッション | [masyaexample (1)](https://masyaexample.hatenablog.com/entry/2023/03/22/004056)、[masyaexample (2)](https://masyaexample.hatenablog.com/entry/2023/04/07/002209)、[i-love-eurobeat](https://ameblo.jp/i-love-eurobeat/entry-11296281454.html) [個人] |
| ベース | FM ベースが普通。裏の 8 分で根音と 1 oct 上を行き来、16 分の型も。「短く切って裏のベロシティを上げるだけでそれらしくなる」。80〜90 年代のダンスのベースは DX 系の FM が主流 | [masyaexample (1)](https://masyaexample.hatenablog.com/entry/2023/03/22/004056)、[whitepanda924](https://whitepanda924.hatenablog.com/entry/2020/04/25/203538) [個人]、[Wikipedia: Eurobeat](https://en.wikipedia.org/wiki/Eurobeat)、[MusicRadar: synth bass history](https://www.musicradar.com/tuition/tech/a-brief-history-of-synth-bass-502097/5) |
| ブラス・ほか | ブラスは 1 拍ほどの音に ±2 半音のベンド、16 分で動く所は薄く、4 分・8 分は 3〜4 声。ピアノは M1 / JD の明るい音、ギターはパワーコードの 8 分とパームミュート、オケヒ (Fairlight ORCH5) は要所だけ、パッドは saw + LP を奥に | [masyaexample (3)](https://masyaexample.hatenablog.com/entry/2023/06/06/182352)、[さくとく](https://sakutoku.jp/composition/eurobeat/) [個人]、[Wikipedia: Orchestra hit](https://en.wikipedia.org/wiki/Orchestra_hit) |
| ミックス | 全パートの音長を少し詰めてタイトに、キックでベースをサイドチェイン (作例) | [masyaexample](https://masyaexample.hatenablog.com/entry/2023/03/22/004056)、[whitepanda924](https://whitepanda924.hatenablog.com/entry/2020/04/25/203538) [個人] |

雑誌 (Sound On Sound・Attack) にユーロビートの記事は無く、出典はほぼ個人の DTM ブログ。ゲートリバーブのスネアがユーロビートに固有という出典は
見つからなかった。ブラスの立ち上がりの ms は **推定**。

#### 「らしくない」原因 (優先度順)

1. **FM ベースが伸びる**: D 0.25・S 0.6 で 8 分の裏が次の表まで鳴り、裏打ちの「ブン・ブン」が切れない (定番は短く切る)。FM ベースの曲も半分
2. **ブラスのヒットの頭が遅い**: 立ち上がり 12 ms + フィルタが開くまで 40 ms。16 分 (97 ms) の刻みで頭がぼやける
3. キック・スネア・ハット (C C O 休)・オケヒ・ギター・ストリングスのスタッカート・ピアノは定番の範囲で、変えない (決定済みの仕様も多い)

#### 直した内容 (`crates/compose-std/src/compose/sound.rs`)

| 項目 | 変更 |
|---|---|
| ベースの選択 | Octave 1/3・FM 2/3 (従来 2/3・1/3) |
| FM ベース | A 2 → 1 ms・D 0.25 → 0.12・S 0.6 → 0.4・R 50 → 30 ms、音量 0.3 → 0.34 (持続の低下を戻す)。プリセットは変えず作曲の上書きで |
| ブラス | 立ち上がり 12 → 6 ms、フィルタのアタック 40 → 20 ms |

#### 前後

| 指標 | 修正前 | 修正後 |
|---|---|---|
| ベースの音源 (25 曲) | EuroBass 12・FmBass 13 | 7・18 |
| FM ベース 立ち上がり / −20 dB (フレーズ) | 4.8 ms / 1787 ms | 1.0 ms / 501 ms |
| ブラスの立ち上がり (平均) | 9.0 ms | 6.6 ms |
| 主役 − 伴奏 (balance_report、10 曲) | サビ 3.9 (2.2)・シンセリフ 7.5 (2.7)・A メロ 15.0・B メロ 10.5 dB | 3.9 (2.2)・7.4 (2.7)・15.0・10.5 dB。サビで主役に最も近い伴奏は chords −9.4 のまま |
| 曲全体の RMS (20 曲) | −15.7〜−14.9 (平均 −15.27) dBFS | −15.7〜−15.0 (平均 −15.29) |
| peak (20 曲) | 全曲 −1.0 dBFS | 全曲 −1.0 |
| モノラル化 (5 曲) | −0.36〜−0.79 dB | −0.36〜−0.83 dB |

回帰テスト `eurobeat_backing_sound` (15 曲): キックは頭 200 Hz 以上・−20 dB まで 320 ms 以内、オープンハットは 150 ms 以内、FM ベースが半分以上で
1 発が −20 dB まで 700 ms 以内、ブラスの立ち上がり 10.5 ms 以内 (揺れ物込み)。リードのアタック (`euro_lead_attack`) と主役の差 (`lead_stands_out`) はそのまま通る。

#### 見送った提案

- **ブラスのピッチベンド (±2 半音、1 拍の音)**: 譜面の音ごとのベンドは作曲側の変更
- **サビでタンバリン → カウベル**: パーカッションの差し替えはセクションごとの配置の変更 (作曲側)
- **FM ベースの専用プリセット** (DX7 / TX81Z 風のフィードバックのオペレータ): 今の FmBass の上書きで「短く切る」は満たした。音色そのものの作り直しは次の候補

## オーケストラヒット (`orch_hit`、2026-12)

要望: 「euro-beat とかのために orchestra hit 音源が欲しいかも。」。従来の `euro_orch_hit` (saw × 3 + 1 オクターブ上の矩形波 + sub +
ノイズ、ドロップ頭に 1 発) はオーケストラヒットに聞こえていなかったので作り直し、ジャンルに依らない共通の音色 `orch_hit` にした
(旧名 `euro_orch_hit` は別名として読める。手書きの譜面はそのまま新しい音になる)。

### 調査 (出典)

| 観点 | 内容 | 出典 |
|---|---|---|
| 成り立ち | 「多数のオーケストラの楽器を一緒に鳴らした、孤立したスタッカートの音か和音」。1 回の sforzando の演奏を録ったものか、複数の楽器から合成したもの | [Wikipedia: Orchestra hit](https://en.wikipedia.org/wiki/Orchestra_hit) |
| ORCH5 | Fairlight CMI の音色。ストラヴィンスキー「火の鳥」の「魔王カスチェイの凶悪な踊り」冒頭の和音を、低解像度の 8 bit で録り、短 6 度下げたもの。最初の有名なオーケストラヒットのサンプルとされる (名前は ORCH2 とする説もある) | Wikipedia: Orchestra hit、[gearnews: The Story of SARARR](https://www.gearnews.com/the-story-of-sararr/) |
| サンプラーの粗さ | CMI は 8 bit。サンプリング周波数は可変で、長い音を入れるために低く (8〜24 kHz 程度、Series II で最大 32 kHz)。メモリの制約で短く、低いビットでは音色が痩せる | [Wikipedia: Fairlight CMI](https://en.wikipedia.org/wiki/Fairlight_CMI)、Wikipedia: Orchestra hit |
| 編成 | 原曲の冒頭はオーケストラ全体 (弦・金管・木管) の強奏にティンパニ・大太鼓が重なる和音 (**推定**: 譜面の一般的な知識。ORCH5 の楽器の内訳を書いた出典は見つからなかった) | — |
| ユーロビートでの使い方 | オケヒは要所だけ (既出の「ユーロビート (リード以外)」の調査) | [Wikipedia: Orchestra hit](https://en.wikipedia.org/wiki/Orchestra_hit)、さくとく |

### 作り

| 要素 | 値 | 寄せた特徴 |
|---|---|---|
| 弦 | saw × 5、detune 0.16、uni_mix 0.8 | 弦楽器群の厚み |
| 金管 | 同じ高さのパルス (デューティ 25%) 0.35 | 鼻にかかった倍音 |
| 低弦・ティンパニの胴 | 1 オクターブ下の saw (`sub` 0.55)。和音は `[1, 1 5 8 10]` (1 オクターブ下の根音 〜 上の 3 度の 2 オクターブ半) | 複数オクターブの重なり、低い打撃の重さ |
| 打楽器 | ノイズ 0.5 を 40 ms で減衰 (`noise_decay`) | ティンパニ・大太鼓の打撃 |
| フィルタ | LP 1.6 kHz、+1.8 oct を 80 ms で閉じる | 金管の「パッ」と頭だけ明るい音。4 kHz より上は出しすぎない |
| アンプ | A 1 ms・D 300 ms・S 0・R 80 ms | 速いアタックと短い減衰 |
| ピッチ | env2 (D 200 ms) → ピッチ +0.5 半音 (頭が高く落ちる)、→ デチューン ×1.8 | わずかなピッチの落ち (録音の打撃の揺れ)、頭の広がり |
| チェーン | `crush` (8 bit・2 サンプルのホールド = 24 kHz 相当を mix 0.5) → `eq` (hp 70、+2 dB @ 1.5 kHz、lp 5 kHz) → サイドチェイン → ディレイの尾。音量 0.1 → 0.14 (1 発の RMS を旧版と揃える) | 8 bit サンプラーの粗さ、量化ノイズの高域を抑える |

### 前後 (`orch_hit_report`、10 曲の orch トラックで `[1, 1 5 8 10]` (旧 `[1 5 8 10]`) の 1 発をチェーン込みでソロ描画)

| 指標 | 旧 `euro_orch_hit` | 新 `orch_hit` |
|---|---|---|
| 帯域 <120 / 120–500 / 500–2k / 2k–8k / >8k (全体比 dB) | −21〜−31 / −4.5〜−9.6 / −1.6〜−2.9 / −5.9〜−10.0 / −22〜−25 | −12〜−17 / −3.0〜−7.6 / −1.7〜−3.9 / −9.2〜−13.8 / −28〜−33 |
| 倍音の広がり (重心) | 714〜1181 Hz | 464〜871 Hz (低い側に広がった。500 Hz〜2 kHz の芯は同じ) |
| 4 kHz より上 / 8 kHz より上 | −11.0〜−14.1 / −19.5〜−22.4 dB | −14.6〜−19.3 / −25.4〜−29.9 dB |
| 立ち上がり / −20 dB まで | 0〜3 ms / 150〜175 ms | 1 ms / 130〜165 ms |
| 1 発の RMS | −39.2〜−41.8 dBFS | −38.5〜−40.4 dBFS |

ユーロビート 10 曲の曲全体の RMS・peak は変わらない (−15.70〜−15.12 dBFS、peak −1.0)。

### 使いどころ (`transition::orch_hits`、乱数は専用の系列 `orch`)

| 場所 | 確率 | 25 曲の数 |
|---|---|---|
| ドロップ (シンセリフ・サビ) の頭の 1 発 (従来) | 70% | 116 |
| キメの小節 (転調の前) にキック・ベース・パッドと同じ 3+3+2 (準備の和音) | キメのある曲の 60% | 18 曲 |
| サビの途中の 8 小節フレーズの頭 (キメの小節を除く) | 30% | 16 |
| シンセリフの 4・8 小節目の 4 拍目 (モチーフの終わりの音に重ねる合いの手。2026-12 から 4 小節ごとの合いの手が入る小節では置き換える) | リフのセクションの 40% | 32 セクション (64 発) |

1 曲の発数は平均 10 (キメは 3 発と数える)、最多 18 (seed 106)。テスト `orch_hit_sound`: 1 発の <120 Hz が −20 dB 以上・4 kHz より上が
−13 dB 以下・立ち上がり 3 ms 以内・−20 dB まで 200 ms 以内、4 種類の使いどころがどれも出る、1 曲 20 発以内。

例 (聴く場所): eurobeat seed 1 の 17 小節 (リフの頭) と 20・24 小節の 4 拍目 (リフの合いの手)、96 小節 (キメの 3+3+2) → 97 小節 (転調した
サビの頭)。seed 2 の 121・129 小節 (サビの途中のフレーズ頭)。

### 展開の直前の合いの手 (`transition::orch_fills`、2026-12)

要望: 「euro-beat など、オケヒが入っても問題ないジャンルで展開直前の 0.5 〜 1 小節の間に 8 分 4 回とか付点リズムで鳴らす合いの手
オケヒ」。それまでのオケヒはユーロビートだけで、普通の変わり目の直前の連打は無かった。

| ジャンル | 音色 (orch トラック) | 合いの手のある曲 (100 曲) |
|---|---|---|
| ユーロビート | 既存の `orch_hit` (上の「作り」) | 86% (確率 0.85) |
| EDM・トランス | 同じ `orch_hit` と crush (90 年代のレイヴ / トランスのスタブは ORCH5 のサンプルそのもの)。中域の持ち上げ (mid2) は無し、音量 0.14 | 56% (確率 0.5。ユーロビートより控えめ) |
| ニューディスコ | ストリングスのヒット: `disco_strings` を A 5 ms・D 0.15 s・S 0 の短いスタッカートに。hp 200 で 1 オクターブ下の根音の濁りを抜く。音量 0.22 (0.12 では 1 発が 6 dB 小さく、小節の帯域がほぼ増えなかった) | 66% (確率 0.6) |

house・deep house・techno・dubstep・synthwave・chiptune には orch トラックを作らない (譜面は同じ seed で前と同じ)。EDM・トランス・
ニューディスコの orch トラックは合いの手のある曲にだけ現れ、既存のオケヒ (`orch_hits`) はユーロビートだけ。

- **場所**: セクションの変わり目 (直前のセクションがセットアップ・ブレイク・落ちサビでなく、次がドロップ・リフ・A / B メロ・ヴァース・
  ビルド) と、サビ・リフの途中の 8 小節フレーズの頭の、直前の 1 小節。重みはドロップ・リフの頭 3、他の変わり目 2、フレーズの頭 1。
  曲ごとに 2〜4 か所を重み付きで選ぶ (候補が足りなければ少なく)
- **入れない小節**: ギャップ (無音の意図を壊す)・キメ・ロール (スネアのロール・主旋律のロール。同時は濁る)・ウインドチャイム・既存のオケヒ
  (キメ・リフの 4 拍目・フレーズ頭)・インパクト等の頭の FX の尾・後半を抜くリズム変化 (`acc_stop`)
- **重みを半分にする小節**: 吸い込み系の FX (リバースシンバル・リバースキック・リバースクラップ・アップリフター) とスネアのフィル
  (`fill`・`fill_bar`)。ユーロビートのリフ・サビの頭の前はほぼ必ずどちらかがあり、外すと B メロ → サビの合いの手が 0 になる
  (外した版は 20 曲で 1 曲 1.6〜1.9 か所、ドロップ・リフの頭は 0)。重ねると、フィルの 16 分の上に 8 分のヒット、リバースシンバルの頂点に
  最後の打と頭の 1 発が来る
- **形** (`ORCH_FILLS`、乱数は専用の系列 `orch_fill`): 8 分 × 4 (後半の 2 拍、`fx_orch_fill8`、0.4)、付点 8 分 × 2 + 8 分 (後半の 2 拍の
  3+3+2、`fx_orch_filldot`、0.35)、付点 4 分 × 2 + 4 分 (1 小節の 3+3+2、`fx_orch_fill332`、0.25)。キックのリズム変化 (`acc_*`) のある
  小節は同じリズムにする (332 → 1 小節の 3+3+2、half332・dot8 → 付点 8 分 × 2 + 8 分、8th → 8 分 × 4)。和音は `[1, 1 5 8 10]`
  (follow: chord、その小節のコード)
- **頭の 1 発**: 最後の打を次の小節の頭の `fx_orch_hit` に繋ぐ (無ければ足す。EDM・トランス・ニューディスコのドロップ頭の 1 発はここだけ)
- clip 名は `fx_` で始まる (4 小節グリッドの検査では飾り、強弱の処理 `keeps_shape` は触らない)

前後 (20 曲、`orch_fill_places --nocapture`。前はどのジャンルも 0):

| ジャンル | 曲 | 1 曲のか所 | 形 (8 分 × 4 / 付点 / 3+3+2) | 変わり目 | フィル / 吸い込みと同じ小節 |
|---|---|---|---|---|---|
| ユーロビート | 19 / 20 | 3.1 | 17 / 14 / 27 | B メロ → サビ 10・サビ → リフ 14・サビの途中 11・リフ → A メロ 7・A → B メロ 6・イントロ → リフ 5・他 5 | 38 / 36 |
| EDM | 16 / 20 | 3.0 | 18 / 15 / 15 | ドロップの途中 20・ヴァース → ビルド 11・イントロ → ヴァース 10・ドロップ → ヴァース 3・他 4 | 23 / 23 |
| トランス | 16 / 20 | 3.1 | 16 / 15 / 18 | ドロップの途中 15・ヴァース → ビルド 11・イントロ → ヴァース 9・ドロップ → ドロップ 6・ブリッジ → ドロップ 3・他 5 | 22 / 26 |
| ニューディスコ | 17 / 20 | 2.9 | 20 / 12 / 17 | ドロップの途中 21・ヴァース → ビルド 15・イントロ → ヴァース 5・ドロップ → ヴァース 4・他 4 | 18 / 19 |

ロール・ギャップ・チャイム・キメ・既存のオケヒと同じ小節は 0。ビルド → ドロップはロールがあるので入らない (ダンス系)。

音量・帯域 (`orch_fill_report`。合いの手と頭の 1 発を外した版との差。区間は合いの手の小節 + 次の小節の 1 拍目):

| ジャンル (曲) | 曲の RMS / peak | 区間の帯域の増え方 <120 / 120–500 / 500–2k / 2k–8k / >8k | >4k の比・3–8k の山 | モノラル化 | 1 発の RMS |
|---|---|---|---|---|---|
| ユーロビート (5) | 変わらず (−15.9〜−15.2 / −1.0) | −0.1〜0 / −0.1〜0 / +0.3〜+0.5 / +0.1〜+0.3 / −0.1〜0 | ±0.1 dB・+0.0〜−0.4 dB | ±0.02 dB | −40.1〜−38.5 |
| EDM (2) | 変わらず (−15.5・−14.7 / −1.0) | 0 / +0.2 / +0.1〜+0.3 / 0〜+0.1 / −0.1〜0 | ±0.1 dB・0 | ±0.02 dB | −39.0〜−38.8 |
| トランス (2) | 変わらず (−15.1・−14.3 / −1.0) | 0 / 0〜+0.1 / +0.4 / +0.1 / −0.1〜0 | ±0.1 dB・0〜−0.1 dB | ±0.01 dB | −39.0〜−38.9 |
| ニューディスコ (3) | 変わらず (−15.6〜−15.4 / −1.0) | −0.1〜0 / 0〜+0.1 / +0.1 / +0.1 / −0.1〜0 | ±0.1 dB・0 | ±0.02 dB | −39.9〜−39.1 |

増えるのは 500 Hz〜2 kHz の芯だけで、低域 (<120 Hz) の濁り・4 kHz より上・3〜8 kHz の刺さる山は増えない。EQ のブーストは足していない
(ユーロビートの既存の +2 dB @ 1.5k はそのまま)。

聴く場所 (examples の seed、小節は合いの手の小節 → 次の小節の頭):
- ユーロビート seed 12 (`gen_eurobeat`): 24 → 25 (リフ → A メロ、3+3+2)、32 → 33 (A → B メロ、3+3+2)、64 → 65 (リフ → A メロ、付点)、
  112 → 113 (サビ 3 の途中、付点)
- EDM seed 2 (`gen_bigroom`): 16 → 17 (ドロップ 1 の途中、8 分 × 4)、24 → 25 (ドロップ → ヴァース、付点)、48 → 49 (ドロップ 2 の途中、付点)
- トランス seed 5 (`gen_uplifting`): 16 → 17 (イントロ → ヴァース、8 分 × 4)、24 → 25 (ヴァース → ビルド、3+3+2)、88 → 89 (ドロップ 2 の途中、3+3+2)
- ニューディスコ seed 8 (`gen_nudisco`): 24 → 25 (ヴァース → ビルド、付点)、40 → 41 (フェイクドロップ → ビルド、付点)

### サビ・リフの 4 小節ごとの合いの手 (`transition::orch_calls`、2026-12)

要望: 「4 小節を塊としてみた時に 4 小節目の 3, 4 拍目 + 次の小節の頭で 8 分や付点リズムの合いの手を入れたい」。決定: サビとリフ
(イントロのリフと、サビの後のリフ) のセクションで、4 小節の塊ごとに 7 割。A メロ・B メロ・ブレイク・落ちサビは今のまま (変わり目の合いの手だけ)。
ユーロビートだけ (`Family::Euro`。他のジャンルの譜面は変わらない)。

- **場所**: ドロップ (サビ・シンセリフ) の頭から 4 小節ごとの塊の 4 小節目。塊ごとに `P_ORCH_CALL` = 0.7 (乱数は専用の系列 `orch_call`。
  塊ごとに必ず 2 回 (入れるか・形) 引くので、入らない塊があっても後の塊の結果は変わらない)
  2026-12-31 から、サビの 4・12 小節目は曲ごとに片方だけに入れ (`call_end`、0.9)、もう片方は主旋律がつなぐ。8・16 小節目は 0.95 に
  上げて、全体の割合を 7 割前後に保つ (docs/genres/eurobeat.md 16 章)。リフは 0.7 のまま
- **入れない塊**: 変わり目の合いの手 (`orch_fills`) がもうある小節 (二重に鳴らさない)、その他 `orch_fills` と同じ「入れない小節」
  (ギャップ・キメ・ロール・インパクト等の FX・チャイム・既存のオケヒ・`acc_stop`)、セクションの最後の塊で次がブレイク・ブリッジ・
  落ちサビ・曲の終わりのとき、4 小節に満たない塊
- **形** (`ORCH_CALLS`): 8 分 × 4 (3・4 拍目、`fx_orch_call8`、0.5)、付点 8 分 × 2 + 8 分 (3・4 拍目の 3+3+2、`fx_orch_calldot`、0.5)。
  キックのリズム変化のある小節はそれに合わせる (8th → 8 分 × 4、half332・dot8 → 付点、1 小節の 332 → 8 分 × 4 で 4 拍目を揃える)。和音は
  `[1, 1 5 8 10]` (follow: chord。各打はその時のコード、頭の 1 発は次の小節のコード)
- **頭の 1 発**: 同じ clip の 2 小節目に入れる (`<形>_hit`、4 分 + 休符)。次の小節の頭に既にオケヒ (セクション頭・フレーズ頭の 1 発、
  キメ、変わり目の合いの手) があれば付けない (1 小節の clip)
- **シンセリフの 4 拍目の 1 発** (`fx_orch_beat4`) のある小節に入れるときは合いの手に置き換える (同じ 4 拍目を二重に鳴らさない)
- **音量**: ベロシティ 88 (既定 100。変わり目の合いの手より一歩引く)
- **主旋律とぶつからない**: 譜面にしてから (`eurobeat::finish` → `transition::drop_orch_call_rubs`)、主旋律・リフ (ハモリ・ロール込み) の
  同時に鳴る音と半音 (短 2 度・長 7 度、オクターブ違いも。コードトーンどうしでも) でぶつかるオケヒの音を和音から抜く (clip を
  `<名前>_q<番号>` に複製)。全部抜けた打は休符、4 小節目の打が 2 つ未満になったら合いの手ごと外す。最初に作った版 (ぶつかったら
  合いの手ごと外す) は割合が 0.43 まで下がった (30 曲で 284 か所のうち 86 か所が外れた)
- clip 名は `fx_orch_call` で始まる (`ORCH_CALL_PREFIX`)。`orch_hit_sound` の「1 曲 20 発以内」と `orch_fill_places` は数えない

実測 (seed 1〜30、テスト `eurobeat_orch_calls --nocapture`): サビ・リフの塊 568 のうち、この合いの手 344 (8 分 × 4 が 220・付点 124。うち半音の音を
抜いたもの 102)・変わり目の合いの手 49、合わせて **0.69** (テストは 0.55〜0.85)。全部 4 小節目の 3・4 拍目と次の小節の頭だけ、A メロ・B メロの中には
0、主旋律と半音でぶつかる音 0。入らなかった塊は、確率で外れたもの約 3 割、`orch_busy` 44、次がブリッジ・落ちサビ 13。

音量 (`euro_loudness`、10 曲): 曲全体の RMS は −16.49〜−15.63 dBFS で前後とも同じ (1 曲ごとの差 0.03 dB 以内)、peak −1.00 のまま。

聴く場所: eurobeat seed 1 の 20 → 21・24 → 25 (シンセリフ 1、8 分 × 4)、44 → 45 (サビ 1)、56 (サビ 1 の最後、頭はリフ 2 の頭の 1 発)、
100 → 101・104 → 105・108 → 109 (サビ 3。108 は付点)。

### オケヒのティンパニ (`parts::timpani`、2026-12-30)

オケヒの打に、音源 `fm4` で作ったティンパニを 1 音ずつ重ねる (トラック `orch_timp`、末尾)。新しいプラグインは作っていない。

オケヒの鳴る曲 (`orch_census`、全ジャンル × 40 曲)。ほかのジャンルでは鳴らない (prog-house・j-core は音色の定義だけあり、合いの手の確率が 0):

| ジャンル | 曲 | 1 曲の打 | 鳴る区間 | 音色 | ティンパニ |
|---|---|---|---|---|---|
| eurobeat | 40 / 40 | 82 | ドロップ (サビ・リフ) が 3/4、残りは主にヴァース | `orch_hit` + 層 | あり |
| big-room | 26 / 40 | 10.8 | ドロップ | `orch_hit` | あり |
| uplifting | 26 / 40 | 11.6 | ドロップ、イントロ、ヴァース | `orch_hit` | あり |
| euphoric | 16 / 40 | 13.2 | ドロップ | `orch_hit` | あり |
| nu-disco | 28 / 40 | 13.4 | ドロップ、ヴァース、イントロ | ストリングスのヒット | 入れない (ディスコの弦のスタブで、オケヒの音ではない) |
| psytrance | 26 / 40 | 12.9 | ドロップ、ヴァース、イントロ | ズワップ (`psy_zap`) | 入れない (効果音) |

資料:

- 円い膜のモードのうち、空気の質量の影響で周波数が 1 : 1.50 : 1.98 : 2.44 に寄る (1,1)・(2,1)・(3,1)・(4,1) が音程を作る。大きさは
  およそ 5 : 4 : 3 : 1。打つ瞬間に倍音の揃わない短い成分がある。FM (DX7) でも作れ、キャリア 1 本に変調を掛けたメーカーの音色は
  頭の打撃が本物らしい ([Sound On Sound: Practical Percussion Synthesis — Timpani](https://www.soundonsound.com/techniques/practical-percussion-synthesis-timpani))
- 縁に近い所を打つので (0,1) は鳴りにくく、すぐ消える ([HyperPhysics: Timpani](https://hyperphysics.gsu.edu/hbase/Music/timpani.html))
- 60 dB 落ちるまでの実測は (1,1) 0.8 秒・(2,1) 1.7 秒・(3,1) 2.7 秒・(4,1) 1.7 秒 (直径 64 cm)
  ([Acoustics of the orchestral kettledrum](https://www.slideshare.net/slideshow/acoustics-of-the-orchestral-kettledrum/59009243))
- 標準の 4 台の音域は D2〜A3 ([Wikipedia: Timpani](https://en.wikipedia.org/wiki/Timpani))
- オケヒの楽器の内訳を書いた出典は見つからなかった ([Wikipedia: Orchestra hit](https://en.wikipedia.org/wiki/Orchestra_hit) は
  「多くの楽器を同時に」とだけ書く)

作り (資料から):
- `fm4` の繋ぎ方 7 (1→2、3、4): キャリア 3 本が比 1 : 1.5 : 1.98、大きさ 1 : 0.8 : 0.6。(4,1) はいちばん弱いので省く
- 頭の打撃: (1,1) に比 2.76 + 帰還の変調を 30 ms だけ掛ける

作り (推測で決めた値):
- 余韻は (1,1) 0.4・(2,1) 0.65・(3,1) 0.8 秒 (−35 dB まで)。順番は資料の通りだが、オケヒの 1 発に収まるよう上のモードを実物より短くした
- 高さは G2〜F#3 (98〜185 Hz) の 1 オクターブ。胴の 3 本が 98〜370 Hz に並び、基音が 100 Hz より下のキック・サブベースとぶつからない。
  80 Hz のハイパスと 5 kHz のローパスを掛ける
- 和音のいちばん下の音を取る。主旋律とぶつかる根音を抜いた打 (`drop_orch_call_rubs`) は残った音になるので、新しいぶつかりは出ない
- 変調の比・深さ・長さ、音量

eurobeat の前後の値は docs/genres/eurobeat.md 7.8。ほかの 3 ジャンルは 1 トラックのオケヒなので、ティンパニのトラックを足すだけ
(音量はジャンルのファイルの `ORCH_TIMP`)。前後 (`orch_timp_report`、オケヒのある曲を seed 1 から 4 曲、最初の 24 打、マスター前):

| 指標 | big-room (0.45) | uplifting (0.4) | euphoric (0.4) |
|---|---|---|---|
| オケヒ 80〜200 Hz (頭 250 ms) | −36.0〜−39.5 → −30.7〜−34.0 dB | −36.2〜−39.6 → −31.7〜−34.0 dB | −37.4〜−38.6 → −31.6〜−35.4 dB |
| オケヒ 200〜400 Hz (頭 250 ms) | −35.0〜−36.5 → −28.6〜−30.2 dB | −34.8〜−35.4 → −29.3〜−30.7 dB | −35.5〜−35.9 → −29.3〜−30.3 dB |
| オケヒの頭 30 ms | −23.6〜−24.2 → −21.2〜−22.6 dB | −22.7〜−23.8 → −21.6〜−22.8 dB | −23.9〜−25.1 → −22.3〜−23.2 dB |
| キック + ベース 80〜200 Hz (参考) | −21.2〜−24.2 dB | −20.1〜−21.0 dB | −15.6〜−19.5 dB |
| キックの頭 30 ms − ほか全部 | −0.9〜−6.4 → −1.5〜−6.7 dB | 0.7〜3.7 → 0.2〜3.6 dB | 2.1〜7.6 → 1.5〜7.0 dB |
| 主旋律 − (ほかの上物 + オケヒ) | 0.4〜0.6 dB 減 | 0.4〜1.0 dB 減 | 0.5〜1.3 dB 減 |
| 打の間のマスターの出入りの差 | 0〜−0.2 dB | 0〜−0.2 dB | +0.1〜−0.2 dB |

RMS と peak はどの曲も ±0.1 dB。3 ジャンルのオケヒは 80〜400 Hz がもともと eurobeat より 10 dB 以上小さく、増える幅は大きいが、
キックとベースよりは十分小さい。

### 合いの手の刻み (`parts::orch_chop`、2026-12-30)

ユーザーの依頼: 「差し込む時に 16 分で歯抜けで刻んだりすると良いかも」(オケヒごと、ティンパニ込みで刻む)。変わり目の合いの手
(`orch_fills`) の 5 割前後と、eurobeat のサビ・リフで 4 小節ごとに鳴る合いの手 (`orch_calls`) の 3 割を、休みを必ず交ぜた
16 分の型に差し替える。頭の 1 発・リフの 4 拍目・キメは変えない。4 小節ごとの合いの手と nu-disco・psytrance は、試聴で好評だったので
2026-12-31 に足した (下の「範囲を広げる」)。

それまで鳴っていた型 (`orch_census`、各 40 曲。eurobeat の割合はオケヒの配置 1,087 か所のうち)。16 分の刻みはどこにも無かった:

| 使いどころ | 型 (16 分の升) | eurobeat | big-room | uplifting | euphoric |
|---|---|---|---|---|---|
| 変わり目の合いの手 | `x.....x.....x...` | 57 (5 %) | 22 | 20 | 13 |
| 〃 | `........x.x.x.x.` | 21 (2 %) | 17 | 22 | 19 |
| 〃 | `........x..x..x.` | 27 (2 %) | 27 | 28 | 16 |
| サビ・リフの 4 小節ごと | `........x.x.x.x.` | 351 (32 %) | − | − | − |
| 〃 | `........x..x..x.` | 219 (20 %) | − | − | − |
| 頭の 1 発 | `x...............` | 349 (32 %) | 66 | 70 | 48 |
| リフの 4 拍目・キメ | `............x...` ほか | 63 (6 %) | − | − | − |

資料:

- オケヒは短い打 (スタッカート) の和音で、曲の節目を強調するのに使う。「Owner of a Lonely Heart」では効果音ではなくリズムの道具として
  使われ、ドラムのフィルの代わりとも読める ([Wikipedia: Orchestra hit](https://en.wikipedia.org/wiki/Orchestra_hit))
- レイヴのピアノ・スタブのリフは 8 分と 16 分で忙しく打つ。サンプルは残響の途中で唐突に切れ、短く切った残響の粗さが持ち味。
  同じ音を弱くしながら繰り返す手もある ([MusicRadar: 9 tips and production tricks for rave revivalists](https://www.musicradar.com/tuition/tech/9-tips-and-production-tricks-for-rave-revivalists-636301))
- ユーロビート・ハードコア・トランスのオケヒの 16 分の型そのものを書いた資料は見つからなかった

推測で決めたもの: 下の型・割合・強弱・置き分け。

- **型** (2 拍。`X` 強・`x` 弱): `X..x.xX.`・`X.xX..X.`・`Xx.X..X.` (重み 0.4 / 0.35 / 0.25) から曲に 1 つを選び、その曲の刻みは全部同じ型。
  頭と 4 つ目の 8 分の打はどの型にもあり、最後の打の後は 1 升空けて次の拍に着く。euphoric の 3 連の格子のセクションでは、16 分だと
  ほかのパートとぶつかるので 3 連の 8 分の `X.xX.x`
- **置き場所**: 後半の 2 拍 → 次の小節の頭の 1 発。後半の 2 拍にドラムのフィルか主旋律の返し (`reply`) がある小節は前半の 2 拍に置き、
  オケヒ → フィル → 頭の 1 発と受け渡す
- **刻まない小節**: キックのリズム変化 (`acc_*`) があってフィルの無い小節 (前からキックと同じリズムにそろえてある)、1 小節のフィル
  (`fill_bar`)。ロール・ギャップ・チャイム・キメの小節には、もともと合いの手が無い
- **割合** (`ORCH_CHOP` は刻める小節のうちの割合。結果は 40 曲で数えた全部の合いの手のうち): eurobeat 0.7 → 49 %、big-room 0.6 → 50 %、
  uplifting 0.5 → 59 %、euphoric 0.6 → 48 %。残りは元の形
- **余韻**: 刻む小節だけ、オケヒの全部の層とティンパニのリリースを 15 ms にする (`choke`)。eurobeat は残響を切る鍵も打の 0.25 拍後
  (ふつうは 0.75 拍後) にする
- 譜面にした後 (`Hooks::finish`) に clip を差し替えるだけなので、合いの手の場所とほかのパートの譜面は変わらない。乱数は専用の系列 (`orch-chop`)。
  eurobeat は層のずれの乱数を 1 打ごとに引くので、刻みより後のオケヒのずれの引き (±10 ms 以内) は変わる

前後 (`orch_fill_bars_report`、合いの手のある曲を seed 1 から 4 曲、刻んだ小節だけ。前は `ORCH_CHOP` を 0 にした同じ曲の同じ小節):

| 指標 | eurobeat (5 小節) | big-room (6) | uplifting (6) | euphoric (4) |
|---|---|---|---|---|
| 小節の RMS の差 | −0.2〜+0.9 dB | −0.1〜+0.2 dB | −0.1〜+0.1 dB | −0.1〜+0.1 dB |
| 小節の peak (後) | −1.3 dB 以下 | −1.2 dB 以下 | −1.3 dB 以下 | −1.3 dB 以下 |
| オケヒの大きさ (小節) | 0.3〜1.2 dB 減 | 1.6 dB 減〜0.2 dB 増 | 1.7 dB 減〜0.3 dB 増 | 0〜2.0 dB 減 |
| 休みの谷の深さ 80〜200 Hz | 6〜27 → 41〜48 dB | 12〜44 → 25〜88 dB | 8〜32 → 28〜67 dB | 7〜33 → 32〜36 dB |
| キックの頭 − ほか全部 | 0.9〜2.9 dB 増 | 0.2〜0.5 dB 増 | 0〜2.3 dB 増 | −0.2〜+0.8 dB |
| 主旋律 − (上物 + オケヒ) | 0.2〜0.7 dB 増 | 0〜0.2 dB 増 | −0.1〜+0.6 dB | −0.1〜+0.5 dB |

曲全体の RMS はどの曲も ±0.01 dB。リリースを切らずに刻むと、80〜200 Hz の谷は eurobeat で 13〜18 dB にとどまった (切って 42〜48 dB)。
谷の深さは、打と次の打の間が 0.4 拍より広い所の、次の打の 60〜20 ms 前と、打の頭 80 ms の差。前の 3+3+2 は間が広いぶん、もともと深い。

**範囲を広げる** (2026-12-31)。オケヒの鳴るジャンルは `orch_census` で 6 つだけなので、これで全部に入る。割合はどれも推測。

- **eurobeat の 4 小節ごとの合いの手** (`vary_calls`、`ORCH_CHOP_CALL`): 型は変わり目の刻みと同じ (曲に 1 つ)。後半の 2 拍に
  ドラムのフィル・主旋律の返しがある小節と、キックのリズム変化のある小節は刻まない (3・4 拍目に入れる決まりなので、前半へは移さない)。
  続けては刻まない (元の形が必ず間に入る)。ベロシティは元の合いの手と同じ 88 (弱い打は 69)。次の小節の頭の 1 発は、残響を切る
  までの長さも元のまま。割合は 40 曲で 570 か所のうち 169 (30 %)。元の形は 8 分 × 4 が 265、付点が 136
- **nu-disco・psytrance の変わり目** (`ORCH_CHOP` 0.5): ほかのジャンルと同じ型・置き方・余韻の切り方。ティンパニは足さない。
  弦のスタブ (立ち上がり 5 ms) もズワップ (音程が 120 ms で落ちる) も、16 分で打ち直して短く切れる。nu-disco のスウィング
  (ハット・パーカッション・ギターだけ、16 分の裏が 0.03 拍ほど遅れる) は掛けず、キック・ベースと同じストレートのまま

前後 (`orch_fill_bars_report`、seed 1 から 4 曲、刻んだ小節だけ。前は刻みを足す前の同じ小節):

| 指標 | eurobeat 4 小節ごと (14 小節) | nu-disco (6) | psytrance (3) |
|---|---|---|---|
| 小節の RMS の差 | −0.3〜+0.2 dB | 0〜+0.2 dB | 0〜+0.1 dB |
| 小節の peak (後) | −1.2 dB 以下 | −1.3 dB 以下 | −1.2 dB 以下 |
| オケヒの大きさ (小節) | 1.3 dB 減〜0.4 dB 増 | 0.9 dB 減〜0.6 dB 増 | 0.6 dB 減〜0.1 dB 増 |
| 休みの谷の深さ 80〜200 Hz | 4〜8 → 40〜54 dB | 31〜40 → 33〜63 dB | 5〜16 → 20〜31 dB |
| キックの頭 − ほか全部 | −0.6〜+3.3 dB (平均 +1.1) | 0〜0.4 dB 増 | 0.1〜0.4 dB 増 |
| 主旋律 − (上物 + オケヒ) | −0.5〜+1.0 dB (平均 +0.5) | −0.1〜+0.2 dB | 0〜+0.1 dB |

曲全体の RMS は ±0.01 dB。psytrance のズワップは 300 Hz のハイパスがあり、80〜200 Hz の音はもともと無いに等しい (全帯域の谷は
9〜12 → 22〜44 dB)。

検査は `orch_fill_places` (nu-disco・psytrance も) と `eurobeat_orch_calls` (4 小節ごと) に足した (割合、型は曲に 1 つ、3 打続かない、フィルと重ならない、全部の層の余韻を切る)。

### 他のジャンルへの提案 (今回は入れていない)

- EDM (ビッグルーム) のドロップ頭: インパクト・サブドロップに重ねて 1 発 (90 年代のレイヴ・ハードコアの語法。2026-12 から合いの手の後だけ入る)
- ハウス: 90 年代のピアノハウスの合いの手 (ドロップの 4 小節目の 4 拍目)。チェーンの crush を強め (6 bit) にすると古いサンプラーらしい
- チップチューン: 使わない (現代的な音色で、2A03 の音色の制約と合わない)

## 主役の聞き取りやすさ (2026-12)

感想: 「各トラックの音量を調整して欲しい。メインとなる音が聞き取りやすくなる様に」と、「euro beat のリフや主旋律の音があまり
目立っていないので、もう少しアタックが強めになる様にして欲しい」。場面の指定が無いので 5 ジャンル × 10 曲の全セクションを測った。

「主役」はセクションの半分以上の小節でノートがある最初のトラックを `lead` → `keys` → `vox` → `arp` → `pizz` → `chords` → `ep` →
`str` → `pno` → `gtr` → `pad` → `pad2` の順で選ぶ (主旋律、無ければ鍵盤の主題・ビルドのロングトーン、それも無ければ聴かせたい
伴奏)。`lead2` (1 オクターブ上の重ね)・`gtr_lead` (リフのギターのユニゾン) は主旋律と同じ旋律なので伴奏に数えず、主役との差だけ見る。
ハモリ (`harm*`) は lead トラックの中の音なので分けられない (数と位置は `lead_harmony`)。

### 計測の方法 (`balance_report`、`euro_attack_report`)

`cargo test --release -- --ignored balance_report --nocapture` (`BAL_SEEDS` 既定 10・`BAL_GENRE`・`BAL_TRACKS=1`)。
曲を 1 回描画しながら、トラックごとの寄与 (volume / pan の後・マスターの前。`Renderer::render_stems`、テスト専用) を 10 ms ごとに
解析する: 帯域 (<200 / 200–500 / 500–1k / 1k–5k / >5k Hz、2 段の Butterworth のローパスの差)、K 特性 (ITU-R BS.1770 のシェルフ +
38 Hz のハイパス) のエネルギー、Side。セクションごとに、主役のノートがある小節で主役が最大の −30 dB 以上で鳴っている 10 ms だけを使う。

- **主役 − 伴奏**: 主役と、伴奏 (ドラム・ベース・変わり目の FX・重ねを除く上物の合計) の K 特性のエネルギーの比 (dB)。トラックごとの
  エネルギーを足すので、相関のある音は少し小さく出る
- **主役 − それ以外 (帯域ごと)**: 伴奏 + ドラム + ベースの合計との比。1k–5k (明瞭度の帯域) が主な指標。**1k–5k で負ける割合**は
  50 ms ごとに主役がそれ以外より小さい割合 (マスキングの目安)
- **主役との差**: トラックごとの K 特性のエネルギーと主役の差
- **主役 S/M**: 主役の Side / Mid (芯が中央にあるか)。**マスターの落ち**: キックが鳴っている 10 ms のマスター (コンプ + リミッタ) のゲインの、
  キックの無い 10 ms との差
- **リードのサイドチェインの落ち・wet**: リードだけを描画し直し (サイドチェインを外す / さらにディレイ・リバーブを 0 に)、
  リードが主役のセクションのエネルギーを比べる

`euro_attack_report`: ユーロビート 40 曲の lead (音源・チェーン・音量) で 16 分のリフ (145 BPM、1 音 103 ms) を描画し、各音の頭 0〜25 ms と
25〜80 ms の RMS の差 (**頭 − 胴**)、1 ms の RMS が頭 40 ms の最大の −3 dB に届くまで (**立ち上がり**)、RMS を音源ごとに平均する
(4 つ打ちのキックを音量 0 で置いてサイドチェインを効かせた版も)。

### 修正前 (f6b7b3c、5 ジャンル × 10 曲)

- 主役を埋もれさせていたのはほぼ **パッド**: トランスのドロップで主役と同じ大きさ (−0.2 dB)、ビルドではロングトーン (vox) より大きい
  (ハウス +6.1、EDM +3.7、トランス +1.3 dB)。次がコード (ドロップで −6.7〜−7.6 dB)・pad2・アルペジオ
- 最も埋もれていたのは **トランスのドロップ** (主役 − 伴奏 −1.8 dB、1k–5k で負ける割合 93 %)、**ユーロビートのサビ** (−1.5 dB、86 %)、
  **ハウスのビルド** (−6.2 dB、98 %)。ハウスのドロップは平均 +0.4 dB だが、オルガンのリード (音量 0.14) の曲でピアノのコード
  (0.15) と同じ大きさだった
- チップチューンは主旋律が伴奏より 12〜15 dB 大きく、問題なし (直していない)
- 問題でなかったもの: リードのサイドチェインの落ちは 0.2〜0.4 dB、ディレイ・リバーブで増える分 (wet) は 0.5〜1.3 dB、マスターの
  コンプ / リミッタのキックでの落ちは 0〜1 dB、主役の S/M は −5〜−9 dB (芯は中央)
- ユーロビートのリードの頭 − 胴は 1.0〜1.8 dB (立ち上がりは 1〜4 ms と速いが、頭と持続の差が小さく粒が立たない)。サイドチェインの
  有無による差は 0.1〜0.2 dB で、アタックを潰していない

### 調査 (出典)

| 観点 | 内容 | 出典 |
|---|---|---|
| 基準の置き方 | キックを 0 dB の基準にして、クラップは数 dB 下、リードはキックの「少しだけ下」、パッドは他の楽器より「数 dB 下」で背景に。リードは 2 kHz 付近を少し持ち上げる。リードのサイドチェインはベースより緩く | [Loopmasters: Mixing Electronic Music](https://www.loopmasters.com/articles/2718-Mixing-Electronic-Music-A-Few-Quick-And-Easy-Guidelines) |
| 帯域の住み分け | リードは 1〜5 kHz (3〜5 kHz は耳の感度が高い)、コードは 200 Hz〜3 kHz。リードはコードより 4 dB 小さくても帯域の位置で目立ちうる (大きさだけで決めない)。削るならシェルフで穏やかに。リードは中央 (中央のリードは抜ける)、コード・パッドは適度な幅でモノラルに注意 | [Beat Kitchen: Mixing electronic music](https://beatkitchen.io/guides/electronic-music/09-mixing-electronic/) |
| 主役のいる間だけ削る | 主役 (ボーカル) をサイドチェインにした動的 EQ で、伴奏の上中域を 2 dB 程度から削り始める | [iZotope: 5 ways to use dynamic EQ with sidechain](https://www.izotope.com/en/learn/5-ways-to-use-dynamic-eq-with-sidechain) |
| | ボーカルとパッド・ギターは 1〜4 kHz でぶつかる典型 | [Boris FX: frequency masking](https://borisfx.com/blog/frequency-masking-explained-and-how-to-fix-it/)、[Sound On Sound: dynamic EQ (Cubase)](https://www.soundonsound.com/techniques/cubase-frequency-2s-dynamic-eq) |
| 目安の幅 | 数値はフォーラムと教材で大きく割れる (シンセを −3〜−6 dB、キックを −8〜−10 dB のピークなど)。基準はリファレンスと聴き比べで決める、が共通 | [KVR](https://www.kvraudio.com/forum/viewtopic.php?p=7523810)、[Waves](https://www.waves.com/how-to-mix-electronic-music)、[Sage Audio](https://www.sageaudio.com/articles/mix-edm-tracks) |
| ユーロビートのリードのアタック | 抜けは頭の一瞬のピッチ変化から (ピッチ EG は最速のアタック・短い decay)。アンプは A 0・R 短め、ゲートで後ろを切る (上の「ユーロビートのリード」の調査) | [necobit](https://necobit.com/2017/03/howtomake_eurobeat_synthlead.html)、[さくとく](https://sakutoku.jp/composition/eurobeat/) |
| | プラック (粒の立つ音) は短いアタックと速い decay、余韻はリリースで決める | [MusicRadar: melodic techno synth](https://www.musicradar.com/how-to/how-to-program-a-melodic-techno-synth-sound) |

「主役 − 伴奏が何 dB」「パッドを主役より何 dB」を明記した一次資料は見つからなかった。下の基準の数値は上の「数 dB 下」「2 dB 程度から」と
修正前の分布から決めた **推定**。

### 決めた基準 (推定)

| 場面 | 基準 | 回帰テスト (`lead_stands_out`、5 ジャンル × 2 曲、最初のドロップ相当まで) |
|---|---|---|
| 主旋律 (lead・keys) が主役 | 主役 − 伴奏 +3 dB 以上 (ジャンル × セクションの平均) | 曲ごとに +2 dB 以上 |
| 同上 | 1k–5k の主役 − それ以外 (ドラム・ベース込み) −2 dB 以上 (平均)。ハット・クラップと同じ帯域なので 0 dB は求めない | 曲ごとに −4.5 dB 以上 |
| 同上 | 伴奏のどのトラックも主役より 4 dB 以上小さい (パッドは「数 dB 下」の背景) | 同じ |
| 同上 | 主旋律の重ね (lead2・gtr_lead) は主役より 2.5 dB 以上小さい | 同じ |
| vox (ビルドのロングトーン) が主役 | 主役 − 伴奏 0 dB 以上、どの伴奏も 2 dB 以上小さい (ビルドはパッドの盛り上がりも聴かせる) | 同じ |
| ユーロビートのリフ・主旋律 | 頭 − 胴 2.5 dB 以上 (2026-12 の見直しで 3.5 dB 以上)、立ち上がり 2 ms 以内、16 分のリフの RMS が修正前から 1 dB 以内 | `euro_sabi_vs_riff` (seed 1〜12 の riff、頭 − 胴 3.5 dB 以上・立ち上がり 2 ms 以内・RMS −26.5 dBFS 以上。もとは `euro_lead_attack`) |

### 直した内容 (`crates/compose-std/src/compose/sound.rs`)

| 項目 | 変更 |
|---|---|
| 伴奏の音量 (`balance`、`accomp_cut`) | 主旋律 (lead・keys・vox のどれか) がセクションの半分以上の小節で鳴るセクションの頭で、伴奏の音量を保持 (`hold`) で下げ、鳴らないセクションの頭で戻す: pad −7 dB (vox だけのセクションは −11 dB)、pad2 −4、arp・pizz −3、chords・ep・str・pno・gtr・gtr2 −2 (ハウスの chords は −4。ピアノ / スタブが鍵盤のリードと同じ帯域)。チップチューンは変えない。イントロ・アウトロ (主役がパッド) は元の音量 |
| 主旋律の鳴らないドロップ (`ease_bare_drops`、2026-12-27 に追加) | `balance` の後にジャンルが主題を外したドロップ (リフ・ループ・303 だけのドロップなど。主旋律のトラックが 1 音も鳴らない) は、下げ幅を dB で半分に戻す: pad −3.5 dB、pad2 −2、arp −1.5、chords・gtr −1 (ハウスの chords は −2)。幅も同じだけ狭める。リフやスクリーチが主役になるので全部は戻さない。後半から主題が入るドロップは変えない (検査 `bare_drop_backing_eased`) |
| 明瞭度の帯域を空ける | 同じトラックのチェーンの最後に eq (2.5 kHz を中心に −3 dB、Q 0.7) を常時 (2026-12 の「高域の戻し」で −2 dB に) |
| 中央を空ける | 同じトラックのチェーンの最後に `width` を足し (`fx.width<N>.amount`)、下げている間は下げた分だけ広げる (Side は元の大きさのまま、Mid だけ下がる)。ステレオの広がり (S/M) とモノラル化を修正前と同程度に保つ (下の表) |
| マスター音量 (`compose.rs` の `master_volume`) | 伴奏を下げた分の曲全体の RMS を戻す: house 1.1 → 1.15、trance 1.12 → 1.15、EDM 1.1 → 1.15、ユーロビート 1.05 → 1.09 (ピークはリミッタの −1 dBFS のまま) |
| ハウスのオルガンのリード | 音量 0.14 → 0.18 (鍵盤のリードの中で最も小さく、ピアノのコードと同じ大きさのドロップがあった) |
| ユーロビートのリードのアタック (`punch`、厚いリード・シンセリフ用・明るい saw リード・矩形波重ねの 4 種) | アンプを A 1 ms・D 80 ms (時定数 20 ms)・S 0.45 に (頭だけ大きくすぐ落とす)、フィルタエンベロープを +1.8 oct 以上・60 ms (頭を明るく)。持続が下がる分は音量 ×1.4 (+2.9 dB) で戻す。プリセット自体は手書きの譜面が使うので変えず、作曲の上書きで。ピッチの落とし・ノイズの息・ユニゾン・チェーンは変えない (後に D 50 ms・S 0.35・R 40 ms まで・+2.2 oct 40 ms・×1.75 に見直した。「ユーロビートのリード」) |

### 前後 (5 ジャンル × 10 曲、主旋律のセクション)

主役 − 伴奏 と 1k–5k の主役 − それ以外 は平均 (括弧は最小)。負ける割合は 1k–5k で主役がそれ以外より小さい 50 ms の割合。

| ジャンル | セクション (主役) | 主役 − 伴奏 (dB) 前 → 後 | 1k–5k (dB) 前 → 後 | 負ける割合 前 → 後 | 主役に最も近い伴奏 前 → 後 |
|---|---|---|---|---|---|
| House | drop (lead) | 0.4 (−7.8) → 7.8 (1.1) | −1.2 (−11.9) → 3.6 (−4.6) | 0.62 → 0.37 | pad −2.1 → pad −10.6 |
| House | build (vox) | −6.2 (−8.6) → 5.0 (2.8) | −6.8 → −0.7 | 0.98 → 0.46 | pad +6.1 → pad −5.9 |
| House | break (lead) | 2.2 (−4.6) → 10.2 (5.3) | 2.5 → 10.6 | 0.47 → 0.15 | pad −2.4 → pad −10.6 |
| Trance | drop (lead) | −1.8 (−3.6) → 4.3 (2.4) | −4.1 (−5.9) → −1.6 (−4.1) | 0.93 → 0.66 | pad −0.2 → pad −7.9 |
| Trance | build (vox) | −2.0 (−4.3) → 7.3 (5.6) | −4.7 → −1.1 | 0.95 → 0.58 | pad +1.3 → pad −10.6 |
| Trance | verse (keys) | 1.2 (−2.2) → 8.3 (5.0) | −0.9 → 1.3 | 0.65 → 0.50 | pad −2.0 → pad −9.7 |
| Trance | break (keys) | 4.1 (−1.4) → 10.5 (4.3) | 6.7 → 12.9 | 0.28 → 0.10 | pad −5.3 → str −9.4 |
| EDM | drop (lead) | 2.2 (−0.6) → 8.5 (4.7) | 2.1 (−1.4) → 4.7 (2.1) | 0.30 → 0.12 | pad −3.3 → pad −10.8 |
| EDM | build (vox) | −3.9 (−6.7) → 6.4 (3.2) | −4.7 → −1.3 | 0.86 → 0.70 | pad +3.7 → pad −8.0 |
| EDM | verse (keys) | 0.2 (−4.7) → 6.9 (1.8) | −2.5 → −0.3 | 0.75 → 0.59 | pad −0.8 → pad −8.3 |
| EDM | break (keys) | 1.4 (−2.5) → 8.6 (4.7) | 1.7 → 9.0 | 0.42 → 0.11 | pad −1.8 → pad −9.3 |
| Eurobeat | synth riff (lead) | 1.4 (−3.6) → 7.4 (2.7) | −1.8 (−6.5) → 0.6 (−3.8) | 0.69 → 0.44 | pad / pad2 / gtr_lead −3.6 → gtr_lead −3.1 (pad −11.6) |
| Eurobeat | sabi (lead) | −1.5 (−3.3) → 3.7 (2.1) | −3.3 (−6.5) → −0.7 (−4.4) | 0.86 → 0.55 | pad −1.8 → chords −9.3 |
| Eurobeat | A / B melo (vox) | 6.1 / 2.3 → 15.0 / 10.3 | 1.7 / −1.8 → 4.5 / 1.3 | 0.29 / 0.67 → 0.11 / 0.30 | pad −8.3 / −3.3 → −20.4 / −15.3 |
| Chiptune | theme A / B (lead) | 11.8 / 12.8 (変えていない) | 1.2 / 2.5 | 0.31 / 0.17 | pulse2 −12.7 / −14.5 |

残り: トランスのドロップは 1k–5k でまだ平均 −1.6 dB (66 % の 50 ms で負ける)。相手はクラップ・オープンハット・パーカッション
(主役の −5.6〜−8 dB。K 特性) で、ドラムの音量はジャンルの量感なので下げていない。

ユーロビートのリードのアタック (40 曲、音源ごとの平均。キックありは 4 つ打ちのサイドチェインを効かせた版):

| 音源 (曲数) | 頭 − 胴 前 → 後 (dB) | 立ち上がり 前 → 後 (ms) | 16 分のリフの RMS 前 → 後 (dBFS) | キックあり 頭 − 胴 / RMS 前 → 後 |
|---|---|---|---|---|
| 厚いリード `euro_thick_lead` (23) | 1.43 → 3.59 | 1.1 → 1.0 | −24.9 → −25.1 | 1.46 / −25.4 → 3.63 / −25.6 |
| シンセリフ用 `euro_hyper_saw` (9) | 1.79 → 3.16 | 0.9 → 0.9 | −25.4 → −24.4 | 1.75 / −25.9 → 3.13 / −24.8 |
| 明るい saw リード `euro_lead` (5) | 1.01 → 3.71 | 3.8 → 1.1 | −24.7 → −25.7 | 1.25 / −25.2 → 4.01 / −26.2 |
| 矩形波重ね (supersaw) (3) | 1.05 → 3.49 | 2.8 → 1.0 | −24.7 → −25.5 | 1.15 / −25.1 → 3.59 / −25.9 |

16 分 (103 ms) の音でも頭 25 ms が 3〜4 dB 大きく、音量は ±1 dB に収まる (サビの主旋律が 16 分で刻まれても同じ形)。伸ばした音の
持続は 0.75 × 1 → 0.45 × 1.4 (−1.5 dB) だが、伴奏を下げたのでサビの主役 − 伴奏は +5.2 dB 上がった。

### 全体への影響

| 指標 | 修正前 | 修正後 |
|---|---|---|
| 曲全体の RMS (10 曲の平均。house / trance / EDM / ユーロビート / チップ) | −15.8 / −14.9 / −15.7 / −15.4 / −15.9 | −15.7 / −14.9 / −15.6 / −15.3 / −15.9 |
| peak | −1.0 dBFS (リミッタ) | −1.0 dBFS |
| S/M (seed 1・2・3・42) | house −10.1〜−5.0、trance −8.9〜−5.5、EDM −8.4〜−5.5、ユーロビート −9.9〜−7.7 | house −10.5〜−4.7、trance −9.2〜−5.8、EDM −8.2〜−5.7、ユーロビート −10.7〜−8.1 |
| モノラル化の最悪 | −1.20 dB (house 42) | −1.28 dB (house 42。しきい値 −1.5 dB) |
| >2k の L/R 相関の最小 | −0.07 (trance 2) | −0.23 (house 2)、−0.20 (trance 2) |

伴奏の Side を保つために幅を広げたので、高域 (>2 kHz) で逆相の成分がやや増えた (モノラル化は全体で −1.28 dB 以内)。
Side も下げると (幅を広げない) ユーロビートの S/M が −11〜−12 dB になり `stereo_width_and_mono` の −10.5 dB を割るので、広げる方を取った。
ユーロビート seed 42 (テストの曲ではない) は修正後 −10.7 dB で、主役 (中央) が大きくなった分だけ狭くなっている。

### 見送ったもの

- **ドラム (クラップ・ハット) を主役の間だけ下げる**: 1k–5k の残りの相手だが、ダンスミュージックの量感と、ドロップが最も厚いという仕様を優先した
- **動的 EQ (主役が鳴った瞬間だけ伴奏を削る)**: レンダラに機能が要る。セクション単位の音量と常時の浅い EQ で基準を満たした
- **ハモリ (`harm*`) の音量**: lead トラックの中の音で、作曲側 (`harmonize`) の担当範囲。和音の合計の跳ねは `lead_harmony` で 2.5 dB 以内
- **主旋律を 16 分で刻む**: 作曲側の変更 (別の担当)。アタックは短い音でも保たれる形にした

### テクノ (2026-12 追加、`crates/genres/peak-time/src/peaktime.rs`)

音程のあるパートはすべて `peaktime.rs` の `tracks` で作る。ドラムと変わり目の FX は sound.rs の共通の作り方にキット `techno` を当てる。

| パート | 音源 | チェーンの要点 |
|---|---|---|
| kick | キット techno (50 Hz で終わる短いキック、主音に tune) | 他のジャンルと同じ |
| rumble (曲の 75%) | 長い decay (2.5) のキック、tone 0 | Reverb (size 0.82〜0.92、mix 1、dry 0、width 0) → EQ (HP 32 / LP 110〜160 Hz / 70 Hz +2 dB) → duck (kick、0.92)。音量は曲ごとに試し描画で決める (下の「ランブルの大きさ」) |
| bass | `techno_bass` (アシッドの型のときは `techno_acid`) | カットオフ 220〜300 Hz、drive、サイドチェイン |
| pad | `techno_drone` (16 拍の LFO でフィルタを揺らす) | 短いリバーブ、ヴァースでフィルタを開く |
| chords (スタブ) | `techno_stab` | カットオフ 750〜1200 Hz、付点 8 分 / 8 分のディレイ (帰還 0.5、mix 0.28)。リバーブは使わない |
| arp | `techno_pluck` | ディレイ |
| lead | `techno_lead` / `techno_acid` + drive / `techno_stab` の単音 | ディレイ、ホール |
| lead2 | `techno_pluck` の明るい変種 | 最後のドロップは頭から、他は後半 |
| keys / vox | `techno_keys` / `techno_vox` | ブレイクの主題 / ビルドのロングトーン |
| hat / ohat | キット techno | tone 0.45、3.5 kHz -3 dB、LP 9 kHz (ohat は 11 kHz、decay 0.45) |

計測 (seed 1〜40、明るさ 1 / 3 / 5 × 3 seed):

- RMS -16.5〜-14.9 dBFS (49 曲)、peak は全曲 -1.0 dBFS (リミッタの天井)、NaN 0。リミッタ前のピークは天井 +0〜+3.8 dB (中央 +2 dB 程度。キックとリードの頭が重なるところ)。ドロップとブレイクの差は 3 dB 前後で残っている。
- 単体 (`peaktime_sound`):
  - キックは頭 268 Hz → 120 ms で 60 Hz、-20 dB まで 270 ms。
  - ランブルは 120 Hz 以下が -0.7 dB (ほぼ全部)、-20 dB まで 755 ms。左右差 0 (モノラル)。
  - ハットの重心 9.3 kHz → 調整後 9 kHz 以下 (ハウスは 10.5 kHz 以下)。
  - スタブの重心 586 Hz。
- ランブルの大きさ (`peaktime::level_rumble`、2026-12 修正):
  - 修正前 (音量 0.11 固定、マスター 1.08) は、ランブルのある曲が RMS -17.4〜-14.5 (平均 -15.8)、無い曲が -17.0〜-16.3 (平均 -16.5) で、peak が天井に届かない曲もあった (seed 13: -1.7、14: -1.5)。
  - 原因: ランブルは伸ばしたキックをリバーブで重ねるので、前の拍の余韻と次の拍が同じ高さで干渉する。キックの高さ (主音に合わせた tune)・テンポ・リバーブの大きさの組み合わせで、ランブルだけの大きさが 9 dB ほど変わる (seed 13 の譜面で tune を -6〜+6 に振ると -21.2〜-13.2 dBFS。ローパスの周波数はほぼ効かない)。キックと打ち消し合って曲が静かになる組み合わせもある。
  - 直し方: 作曲の最後に、曲のテンポで 8 小節の 4 つ打ちをランブルだけ描画し (キックは duck のトリガーにだけ使う。数十 ms)、後半 4 小節の RMS が -27 dBFS になるよう音量を決める。そのうえでマスターを 1.21 にした。
  - 修正後: ランブルのある曲 -16.5〜-14.9 (平均 -15.56、39 曲)、無い曲 -16.1〜-15.3 (平均 -15.55、10 曲)。有無による差は 0.01 dB。
  - 残る差 (1.6 dB) は主に編曲 (キックの鳴る小節の割合、ブレイクの長さ) による。回帰テストは `peaktime_loudness` (8 曲、RMS -17〜-14・peak -1.3 以上・有無の差 1 dB 以内)。
- リバーブの本数の検査 (`sound_chains`) では、ランブルのリバーブを数えない。100% wet でキックを伸ばす音作りで、空間ではないため。

### ディープハウス (2026-12 追加、`crates/genres/deep-house/src/deephouse.rs`)

音程のあるパートはすべて `deephouse.rs` の `tracks` で作る (テクノと同じ形)。ドラムと変わり目の FX は sound.rs の共通の作り方にキット `deep` を当てる。他のジャンルと音源を共有しない (`timbre_report` の共有 0)。

| パート | 音源 | チェーンの要点 |
|---|---|---|
| kick | キット deep (頭 140 Hz 前後 → 120 ms で 46 Hz、-20 dB まで 280 ms、クリックが house より弱い)。tune は -2〜0 | 他のジャンルと同じ |
| bass | `deep_sub_bass` (三角波 + サイン、LP 300 Hz、glide 30 ms) / ベースの型が `bass_tech` のときは `deep_roll_bass` (saw、LP 280〜340 Hz・reso 0.3、頭を半音下から) | サブ: EQ (HP 32 / LP 2.5 kHz)、サイドチェイン 6 dB。ローリング: drive (1.5、mix 0.2)、サイドチェイン 10 dB (キックと同じ拍に音があるので深め) |
| pad | `deep_pad` (saw × 4、LP 400 Hz、立ち上がり 1 秒、フィルタの LFO 16 / 8 拍) | コーラス、リバーブ (size 0.7、mix 0.28)、キックで duck 0.4、幅 1.3。ヴァースは 900 Hz、ドロップは 1400 Hz に開く |
| pad2 | `deep_pad` の明るい変種 (LP 2.4 kHz、1 オクターブ上) | リバーブ無し (コーラスと幅 1.6 で広げる)。ドロップの山の 8 小節・ブレイク・落ちサビ |
| chords (スタブ) | `deep_stab` (サイン + 1 オクターブ上の矩形波 0.2 + ノイズのクリック、LP 950〜1250 Hz、減衰 0.25 秒) | 付点 8 分のディレイ (帰還 0.4、mix 0.25)。リバーブは使わない。`[1 3 5 7 9]` の和音 (短 9 度になる小節は 7 度まで) |
| lead | `deep_keys` (エレピ、7 割) / `deep_stab` のオルガンの単音 (3 割) | トレモロ (1 拍、左右)、付点 8 分のディレイ、ホール (size 0.66、mix 0.2) |
| lead2 | `deep_keys` の短い変種 | リバーブ無し、8 分のディレイ |
| keys / vox | `deep_keys` / `deep_pad` の速い変種 | ブレイクの主題 (ホール mix 0.3) / ビルドのロングトーン |
| hat / ohat | キット deep | 裏のオープンハットは小さめ (0.12。house は 0.17) |
| perc | `perc_deep` (リム) / `perc_house` (コンガ風のタム) | スウィング |

スウィング (`sound::groove` のジャンルの表 `swing`): 16 分の裏を 1/128 拍で 38 / 39 遅らせる (59.4 / 60.9 %)。ハット・シェイカー・パーカッション・ベース・スタブに掛け、キック・クラップはストレート。house は従来どおり 35〜37 をハット・シェイカーだけ (乱数の使い方も同じなので house の譜面は変わらない)。スタブのパターン (`dstab_*`) は 16 分の裏をハットと揃って遅らせるため、付点の音価を使わず 16 分と 8 分の頭だけで書いた。

計測 (seed 1〜20、明るさはおまかせ):

- RMS -15.4〜-14.8 dBFS (平均 -15.1、ばらつき 0.6 dB)、peak は全曲 -1.0 dBFS (リミッタの天井)、NaN 0。
- ベースの種類による差: 最初は `bass_tech` の曲が 0.7 dB 小さかった (ローリングは短い音でキックと同じ拍に置くので、キックの間を長い音で埋めるサブより平均の音量が小さい)。マスターを `bass_tech` の曲だけ 1.08 倍にして揃えた (`deephouse::master_trim`。10 曲で差 -0.09 dB)。
- 回帰テストは `deephouse_loudness` (10 曲、RMS -17〜-14・peak -1.3 以上・ばらつき 1.5 dB 以内・ベースの種類による平均の差 0.5 dB 以内)。
- 単体 (`deephouse_sound`): キックの -20 dB まで 280 ms、2〜8 kHz の割合 -42.6 dB (house -36.0 dB)。ハットの重心 9.2 kHz。スタブの重心 790 Hz。サブ寄りのベースは 120 Hz 以下が -0.4 dB (ほぼ全部)。
- リバーブは 1 曲 7 本 (pad・lead・keys・vox と共通のクラップ・スネア・ライザー)。

見送ったもの:

- コードメモリー (和音の形のまま半音で平行移動): 作曲側の記法の追加が要る (中)。
- 短い声ネタ: 合成では難しい。
- スウィングの 70〜80 % (調査の検索結果の要約にあった値): 本文で確かめられなかったので、house より強い 59〜61 % にした (推定)。

### ダブステップ (2026-12 追加、`crates/genres/melodic-dubstep/src/melodicdubstep.rs`)

音程のあるパートはすべて `melodicdubstep.rs` の `tracks` で作る (テクノ・ディープハウスと同じ形)。ドラムと変わり目の FX は sound.rs の共通の作り方にキット `dub` を当てる。他のジャンルと音源を共有しない。
配信の BGM なので、ブロステップの金属的なグロウルではなく、メロディとコードのある控えめな方向 (メロディック・ダブステップ / チルステップ寄り) にした (統括の判断。ユーザー未確認)。

| パート | 音源 | チェーンの要点 |
|---|---|---|
| kick | キット dub (46 Hz、0.2 秒)。主音へ tune。音量 0.6 (他は 0.5。1 小節に 1〜2 発なので頭を立てる) | 他のジャンルと同じ |
| clap (3 拍目) | キット dub の**スネア** (太い胴 + 長いノイズの尾) | EQ (HP 150 Hz、7 kHz の高域シェルフ -3 dB)、ルーム (mix 0.28) |
| bass (ウォブル) | `dub_wobble` (saw × 2 + 1 オクターブ下の矩形波、LP 260〜300 Hz・reso 0.7、フィルタの LFO はドロップ 4.0 oct)。3 曲に 1 曲は `dub_reese` (saw × 3 のデチューン、LP 400〜440 Hz・reso 0.45、0.15 Hz でカットオフを ±0.5 oct) | 音量 0.37 (ドロップは +1.5 dB)。drive (2.4、mix 0.45。ドロップは +0.6)、EQ (HP 110 Hz・800 Hz +2 dB・LP 5 kHz・2.5 kHz -2 dB・5 kHz の高域シェルフ -3 dB)、サイドチェイン 6 dB。中央 |
| bass2 (応答のグロウル) | `fm_bass` を変えた FM のグロウル (比 1・指数 2、LFO1 (テンポ同期 1/16・1/16T・1/32) で指数 ±2.5・カットオフ ±0.8 oct、BP 750 Hz・reso 0.55 をフィルタの LFO 1.4 oct で動かす)。ドロップの掛け合いの応答だけ | 音量 0.34。drive (3.5、mix 0.6)、EQ (HP 150 Hz・LP 4.5 kHz・2.5 kHz -3 dB・5 kHz の高域シェルフ -4 dB)、サイドチェイン 6 dB。中央 |
| sub | `dub_sub` (サイン + 2 倍音 0.12)、音量 0.25。ウォブルの配置を写す (`layer_low`) | EQ (HP 28・LP 150 Hz)、キックで duck 0.8 (0.6 拍)。中央・ドライ |
| pad / pad2 | `dub_pad` (saw × 4、LP 1.5 kHz、立ち上がり 0.6 秒、LFO 8 拍) / その 1 オクターブ上の明るい変種 | コーラス、リバーブ (size 0.85、mix 0.3。pad だけ)、キックで duck (2 拍で戻す)、幅 1.9 |
| chords | `dub_keys` (減衰 1.2 秒)。1 拍目 / 1 拍目と 2 拍目の裏のまばらな和音 | 付点 8 分のディレイ (帰還 0.35、mix 0.22)。リバーブ無し |
| lead | `dub_lead` (saw × 3 + 1 オクターブ下の三角波、LP 2.4 kHz、遅いビブラート、3 ボイス = ハモリを重ねられる) | EQ (3.5 kHz -2 dB、6 kHz の高域シェルフ -2 dB (「高域の戻し」で -4 から))、付点 8 分 / 4 分のディレイ、ホール (size 0.8、mix 0.22) |
| lead2 / keys / vox | `dub_keys` の短い変種 / `dub_keys` / `dub_pad` の速い変種 | 6 kHz の高域シェルフ -3〜-4 dB |
| hat / ohat | キット dub、tone 0.45 (暗め)・LP 11 kHz。裏のオープンハットは 4 拍目の裏だけ (0.12) | |
| perc | リム (2/3) / 低いタム (1/3)。`perc_dub` / `perc_dub_trip` (4 拍目の 3 連) | |
| brk | キット dub のスネアを高く短く (tune +4、decay 0.45、tone 0.55)。ゴーストノート・フィル・密な刻み | EQ (HP 180 Hz・5 kHz -5 dB)、短いルーム (mix 0.12)。音量 0.22 |
| bongo | キット dub のタムを高く短く (tune +14、decay 0.35) = コンガ / ボンゴ風 | EQ (HP 200 Hz)、ノートごとのパン 0.5。音量 0.13 |
| siren | `dub_siren` (矩形波 + サイン、±5 半音を 1 拍で上下) | 付点 8 分のディレイ (帰還 0.6、mix 0.45)、6 kHz 以下に。音量 0.06、左 0.3 |

ウォブル (`melodicdubstep::wobble`): フィルタの LFO はテンポ同期 (周期は拍) で、位相は曲頭からの拍で決まる (`synth.rs` の `control`)。拍位置 t で周期を a → b に切り替えるとき、t が a でも b でも割り切れれば位相 0 同士で繋がる。使う 7 種類 (1/4・1/4T・1/8・1/8T・1/16・1/16T・1/32) はどれも 2 拍を割り切るので半小節の境目は自由に、1 拍を割り切らないのは 1/4T (2/3 拍) だけなので 1 拍の境目は 1/4T 以外で切り替える (`melodicdubstep_sound` が全曲の切り替え位置を検査)。エンジンの変更は要らなかった (周期の `filter.lfo_period` と深さの `filter.lfo_depth` をオートメーションで書き換えるだけ)。周期の切り替えは 4 小節ごとの段の env (`wob_*`、`DROP_RATES` の記法は `|` が小節、小節の中は 1 / 2 / 4 個の音価) で置く (オートメーションは 4 小節の格子)。

計測 (明るさはおまかせ):

- 4 kHz より上の割合 (seed 1、トラック単体): ウォブル -26.6 dB、リード -17.0 dB (回帰テストの上限 -12 dB。ベル系の高音の対処の基準 -7 dB より十分低い)。
- 曲全体 (seed 1〜20): RMS -15.4〜-14.1 dBFS (平均 -14.6、ばらつき 1.3 dB)、peak は 19 曲が -1.0 dBFS (リミッタの天井)・seed 17 だけ -1.3 dBFS、NaN 0。回帰テストは `melodicdubstep_loudness` (10 曲、RMS -17〜-14・peak -1.5 以上・ばらつき 1.5 dB 以内)。ウォブル・サブの持続音が主で波高率の小さい短い曲 (seed 17、2:03) は peak -1.3 dBFS で天井に届く手前で RMS が -14.1 に近づくので、peak の下限を他のジャンル (-1.3) より 0.2 dB 緩くした。
- モノラル互換 (`stereo_width_and_mono`、seed 2): ウォブルとサブを中央に置くと S/M が -11.1 dB で下限 -10.5 を下回ったので、ウォブルのユニゾンの広がりを 0.8 に、パッドの幅を 1.9 にした (ウォブルは 90 Hz 以下を切ってあり、150 Hz 以下の相関・モノラル化の検査は通る)。

見送ったもの:

- フォルマント (ヨイ) の母音フィルタ・ウェーブテーブル・24 dB/oct のフィルタ: エンジンの追加が要る (new_genres.md 5 章の 7・12)。今の 12 dB/oct の LP + レゾナンスで「ワウ」の質感は出る。
- LFO のサンプル&ホールド・ノートごとのリトリガ: 同上。
- スウィング (シャッフル): 本文で値を確かめられなかったので掛けない (3 連はパーカッションだけ)。→ 2026-12 の追加で、スウィングではなく 8 分の 3 連の格子 (長短の 16 分) のハット・ボンゴとして足した (下の「ジャングルとダブの要素」)。
- ブロステップのグロウル・金属的なベース: 配信 BGM の方針で使わない。

#### ジャングルとダブの要素・ウォブルの細かさ (2026-12 追加)

要望: 「dubstep はもっとジャングル要素とダブの中音域の音を強調した方が良さそう。」「dubstep のワブルベースのうねりはもう少し細かいものや 3 連音符の間隔も使ってもらえると嬉しい。」
解釈 (統括): ドラムンベース寄りの速いブレイクビーツ主体にはせず、ハーフタイムの骨組み (キック 1 拍目・スネア 3 拍目) に足す。

調べたこと (出典):

- 初期のダブステップは UK ガラージ (2 ステップ) の実験的なリリースにドラムンベースの要素を入れたところから始まり、系譜にジャングル・テックステップ・2 ステップを持つ。ガラージより最小限で、サブベースが前に出る。リズムはシンコペーションが多く、シャッフルや連符を使うことが多い。3 拍目にスネア / クラップ ([Wikipedia: Dubstep](https://en.wikipedia.org/wiki/Dubstep))。クロイドンで UK ガラージ・グライム・ダブ・ドラムンベースを混ぜた ([Red Bull: history of dubstep music](https://www.redbull.com/gb-en/history-of-dubstep-music))。名前はダブ (リズム隊を中心にしたリミックス、リバーブとディレイの多用) から ([Splice: What is dubstep music?](https://splice.com/blog/what-is-dubstep-music))。
- ジャングルのドラム: アーメン・ブレイク (約 136 BPM) を刻み直して並べ替え、ゴーストノートなどを作る ([Wikipedia: Amen break](https://en.wikipedia.org/wiki/Amen_break))。ドラムンベースの「シャッフル」は各小節の最初のスネアの後の 16 分の連なり ([MusicRadar: 6 jungle / DnB grooves](https://musicradar.com/how-to/program-6-different-jungle-6-dnb-grooves))。ゴーストノートは弱いスネアで、メインのスネアと別の音にするとよい ([SampleFocus: ghost notes](https://samplefocus.com/blog/how-to-produce-ghost-notes-for-organic-drums.md))。ダブステップのドラムはタンバリンなどを少しシャッフルして足す ([Sound On Sound: Dubstep Drums](https://www.soundonsound.com/techniques/dubstep-drums))。
- リースベース: Kevin Saunderson の "Just Want Another Chance" (1988、Reese 名義) のベースで、デチューンした倍音の多い波形 (今は重ねてデチューンした saw の総称)。Renegade "Terrorist" でジャングルに広まった (それまでのジャングルのベースは倍音の少ないサインが多かった) ([Mixmag](https://mixmag.net/feature/kevin-saunderson-reese-bassline-transformed-uk-dance-music-jungle-speed-garage-drum-n-bass)、[Splice: history of the Reese bass](https://splice.com/blog/reese-bass-history/))。
- ダブ: 楽器を抜き差しし、エコー・リバーブで処理する。1970 年代は Roland Space Echo。メロディカは Augustus Pablo ([Wikipedia: Dub music](https://en.wikipedia.org/wiki/Dub_music))。スカンクは裏拍の短いスタッカートの和音、ダブサイレンは初期のダブのサイレン・SF 的な音をまねる発音器、ディレイは暗いテープ風が合う ([zZounds: dub production](https://blog.zzounds.com/2018/06/22/beat-techniques-dub-production/)、[MusicRadar: 25 dub tips](https://www.musicradar.com/tuition/tech/25-dub-tips-34138))。

作ったもの (`melodicdubstep::wobble`・`jungle`・`dub_fx`、`synth.rs` の `dub_reese`・`dub_siren`):

- ウォブルのレート (上の「ウォブル」と genres.md 5d.5): 7 種類、小節・半小節・1 拍で切り替え。5 曲のドロップの時間の割合は 1/4 5.2 %・1/4T 11.0 %・1/8 23.5 %・1/8T 22.0 %・1/16 20.6 %・1/16T 10.7 %・1/32 7.1 % (3 連 43.6 %、1/16 以下 38.4 %)。切り替えは小節 147・半小節 73・1 拍 14 回。前は 1/4 31 %・1/8 44 %・1/8T 12.5 %・1/16 12.5 % (表の割合)、小節の頭だけ。
- ドラム・ダブの要素: genres.md 5d.4・5d.7。キットに無い音はキット dub のスネア・タムの値を変えて作った (エンジンのドラムの種類は足していない)。
- ウォブルの中音域: レゾナンス 0.45 → 0.6、カットオフ 200〜240 → 260〜300 Hz、ドライブ 1.6 (mix 0.3) → 2.4 (0.45)、HP 90 → 110 Hz、音量 0.3 → 0.37、サブ 0.3 → 0.25。高域は EQ のブーストを使わず、カットを弱めた (LP 3.5 → 5 kHz、5 kHz の高域シェルフ -6 → -3 dB、2.5 kHz -3 → -2 dB)。

計測 (`melodicdubstep_sound`、seed 1、曲の中のトラック単体。seed 1 は後ではリースの曲になったので、前後の差には音色の違い (dub_wobble → dub_reese) も含む。ウォブルの曲だけでの前後は未計測):

| | 前 | 後 |
|---|---|---|
| bass の 200 Hz〜2 kHz (bass 全体比) | -2.6 dB | -1.9 dB |
| bass の 200 Hz〜2 kHz (sub 全体比) | -7.4 dB | -1.7 dB |
| bass の 200 Hz より下 (bass 全体比) | -3.6 dB | -4.8 dB |
| bass の >4 kHz / 3.2〜8 kHz の山 | -26.5 / -2.5 dB | -24.2 / -2.2 dB |
| lead の >4 kHz / 山 | -17.0 / -2.3 dB | 同じ |
| brk の >4 kHz / 山 (参考: clap -2.9 / +5.6、hat -0.0 / +16.3) | (無し) | -2.3 / +4.8 dB |
| bongo / chords の >4 kHz | | -32.6 / -20.9 dB |

ノイズのドラム (スネア・ハット) は 1/3 オクターブ帯ごとに上へ行くほどエネルギーが増えるので「山」の値が正になる。ブレイクのスネアは 5 kHz を -5 dB 削り、既存の 3 拍目のスネア (+5.6) より低くした (+7.0 → +4.8)。

曲全体の音量 (`melodicdubstep_loudness`、10 曲): 前 RMS -15.4〜-14.1 dBFS (ばらつき 1.27 dB)・peak -1.0 (seed 17 は -1.4) → 後 RMS -15.5〜-14.3 (ばらつき 1.27 dB)・peak 10 曲とも -1.0。`stereo_width_and_mono`・`lead_stands_out`・`sound_chains` (リバーブ 7 本以下。サイレンにリバーブは足さない) は通る。

20 曲 (`melodicdubstep_shape`) で入った曲数: ゴーストノート 20 (検査)・フィル 20・ボンゴ 20・コードの飛ばし 20・密な刻み 20・シャッフル 12・サイレン 12・スカンク 8・リース 4。

聴く場所: seed 1 (リース) の drop 1 (49〜56 小節。52 小節にフィル)、drop 2 の後半 (81〜88 小節、密な刻み + ボンゴ)、57・89 小節のサイレン、60・64・88 小節のコードの飛ばし。seed 2 (スカンク、ウォブル) の 33〜48 小節、drop の後半 73〜80 小節の密な刻み。seed 4 (シャッフル) の drop 1 (41〜56 小節、ボンゴは 49 小節から)。

見送ったもの:

- メロディカ風のリード: 既存の `dub_lead` (歌う saw) を残した。足すならリードの候補に矩形波 + 息のノイズの音色。
- スプリングリバーブ: エンジンに無い (今のリバーブは FDN)。ディレイの帰還を上げる飛ばしで代えた。
- ブレイクビーツのサンプルの刻み直し: 合成のスネアの 16 分の強弱で近づけた (サンプルは使わない方針)。
- テンポを倍に感じるドラムンベース寄りの刻み: 統括の解釈に沿って使わない (`dub_brk` も強いのは 3 拍目だけ)。

#### ベースを主役に (2026-12 追加、`melodicdubstep::bass_lead`・`wobble`)

要望: 「dubstep のワブルベースをもっとうねりを強めにしたい。まだベースが主役になりきれていない。ベースだけで盛り上げる場面が欲しい。」
上の「ブロステップのグロウルは使わない」方針を、ドロップの応答のベースに限って緩めた (歪みは控えめ、4.5 kHz から上は削る)。

調べたこと (出典):

- レートの譜割り: LFO をテンポに同期し (1/8 から始めるのが定番)、1/4・1/8・1/16 を小節ごとにオートメーションで切り替えてウォブルに変化を付ける。1/8T・1/4T の 3 連も使う。矩形波の LFO は開閉のゲート、サインは滑らかな動き。速さの違う 2 つの LFO を重ねると「喋る」感じになる ([Sound On Sound: Dubstep secrets](https://www.soundonsound.com/techniques/dubstep-secrets)、[Dubspot: Dubstep Wobble Bass in Ableton Live](https://blog.dubspot.com/video-tutorial-making-a-dubstep-bass-in-ableton-live)、[MusicRadar: wobble bass in Logic's ES2](https://www.musicradar.com/how-to/create-wobble-bass-logic-es2-synth))。
- 音作り: FM は倍音の多い素材で、変調を増やすほど明るくうなる。LP と BP を並べて同じ LFO で動かす。歪みは並列にして低域を保つ ([Sound On Sound](https://www.soundonsound.com/techniques/dubstep-secrets))。グロウルは「素材 → 動き (LFO) → フォルマント → 歪み → まとめのコンプ」の 5 段。動かない歪んだベースはグロウルではない。フォルマントは専用のフィルタか、母音の帯域に合わせたレゾナンスのある BP 2 本で代用でき、止めずに動かす。歪みはフィルタの前 (汚れた音を削る) と後 (掃引で倍音が動く) の両方に置くことが多い。サブは 1〜2 オクターブ下のサインで、120 Hz 付近を境に上下を分け、モノにする ([MusicProductionWiki: dubstep growl bass](https://musicproductionwiki.com/articles/how-to-recreate-the-dubstep-growl-bass))。喋るようなベースは約 1/16 のフィルタの LFO と母音のフィルタで作り、ドロップの後半に出す例 (Must Die & Mantis "Culture")。サブは別に持ち、ノッチ / BP の LFO で裂ける音を作る例 (Savant) ([UKF: Bassline dictionary – dubstep](https://ukf.com/read/bassline-dictionary-dubstep/))。
- 構成: ドラムを単純にしてベースに変化を持たせる。ベースの音を 1 か所抜いて別の音に替える (チョップ) と長いループが単調にならない。サブは 1 音に保ち、本体のエンベロープに合わせる ([EDMProd: How to make riddim](https://www.edmprod.com/how-to-make-riddim/))。2 回目のドロップは 1 回目のベースの型のまま刻みを変えるか、別のベースの様式に替える。層は全部を同時に鳴らさず出し入れする ([MusicRadar: killer drop](https://www.musicradar.com/how-to/make-a-killer-drop)、[UJAM: Ultimate Guide to Dubstep](https://www.ujam.com/tutorials/the-ultimate-guide-to-dubstep/))。
- 見つからなかったもの: yoi / yai のフォルマントの具体的な周波数、ドロップ内の「ベースだけ」の小節の定番の位置 (下の位置は 4 小節のまとまりの終わりにした推定)。

作ったもの:

- うねりを強く: ドロップのフィルタの LFO の深さ 2.6 → 4.0 oct、レゾナンス 0.6 → 0.7 (リース 0.35 → 0.45)、ウォブルの 800 Hz +2 dB (トラックの EQ。マスターはブーストしない)、ドロップの間の drive +0.6。2 回目以降のドロップは 1 拍ごとの切り替えと 1/16T・1/32 の多い並び (`DROP_RATES_B`、乱数 `wobble-b`。元の系列 `wobble` も同じだけ引く)
- 主役のミックス: ドロップの間だけ、上物 (pad・pad2・chords・lead2・lead_oct・keys・vox) −3 dB、主旋律 (lead) −1.5 dB、ウォブル +1.5 dB (セクションの頭で効いている音量に掛け、終わりで戻す)
- 掛け合い: 応答のベース `bass2` (FM のグロウル) とウォブルが交互に鳴る。型は 2 小節ごとの後半 2 拍 / 4 小節ごとの 1 小節 / 毎小節の最後の 1 拍 (2 回目以降だけ) をドロップごとに選び、直前のドロップと違う型にする (乱数 `dub-call`)。最後のドロップ (2 回目以降) は毎小節に応答のある型 (毎小節の最後の 1 拍。直前がそれなら偶数小節の後半 2 拍と奇数小節の最後の 1 拍) にして、最後の山を最も厚く保つ (`form_energy_curve`)。応答の clip は 4 小節の格子ごとに 1 つ (`dub_resp_<4 小節の記号>`)。応答の間はウォブルの入力ゲインを閉じる (サブは続く)。1 回目の 16 小節のドロップは 5 小節目から。グロウルの LFO の速さ (1/16・1/16T・1/32) もドロップごとに選ぶ
- ベースだけの場面: ドロップごとに 4 小節のまとまりの終わりの 1 小節 (4 割は 2 小節) で上物の入力ゲインを閉じ (余韻は残る)、ドラム + ベースだけにする。半分はその小節の後半 2 拍で打楽器も閉じてベース (+ サブ) だけにする (乱数 `dub-solo`)。展開直前のリズム変化・キメ・ドロップの最後の小節は避ける。位置はドロップの頭から 2・3・6・7・10・11 小節目 (12 曲)
- 入力ゲインを閉じる env は 4 小節の格子の頭に 1 つ (`dub_mute_<区間>`、`four_bar_grid`)。ドロップ前のギャップ (全トラックの直接音が止まる、最長 2 拍) とは名前で分け、`gaps_and_half_time_are_short` の対象から外した。ベースとサブは閉じないので、打楽器も閉じる 2 拍でも直接音が全部止まることは無い (`melodicdubstep_bass_lead` がサブの鳴りを検査)

計測 (`melodicdubstep_bass_report`、seed 1〜6 のドロップの区間。ベース = bass + bass2 + sub、ミッド = bass + bass2。重心は 1/16 拍ごとの RMS 周波数 (fs/2π·√(Σ差分²/Σx²)) でスペクトル重心の代わり):

| seed | ベース計 % | ミッド % | 500–2k Hz のベースの割合 % | 2k–8k % | 重心の標準偏差 oct | 隣の枠との差 oct |
|---|---|---|---|---|---|---|
| 1 | 53 → 62 | 31 → 40 | 28 → 53 | 21 → 37 | 0.70 → 0.72 | 0.63 → 0.69 |
| 2 | 42 → 52 | 19 → 28 | 18 → 47 | 9 → 35 | 0.88 → 1.07 | 0.75 → 0.93 |
| 3 | 40 → 49 | 17 → 26 | 13 → 39 | 6 → 24 | 0.88 → 1.03 | 0.83 → 1.02 |
| 4 | 49 → 59 | 31 → 42 | 29 → 57 | 25 → 45 | 0.63 → 0.72 | 0.62 → 0.77 |
| 5 | 46 → 54 | 23 → 32 | 23 → 48 | 12 → 31 | 0.75 → 0.83 | 0.60 → 0.77 |
| 6 | 45 → 53 | 18 → 27 | 18 → 47 | 8 → 29 | 0.86 → 1.01 | 0.81 → 0.99 |

- 中域 (500 Hz〜2 kHz) のベースの割合が 13〜29 % → 39〜57 % になり、上物より前に出た。重心の揺れは標準偏差で +0.02〜+0.19 oct (深さを 2.6 → 3.4 にしただけでは 1/4 拍の枠で測ると揺れが減って見えた。1/16 のウォブルが枠の中で平均されるため、枠を 1/16 拍にした)。ドライブは 2.4 → 3.4 にしても揺れはほぼ変わらない (1/4 拍の枠で ±0.01) ので +0.6 にとどめた
- 曲全体 (`melodicdubstep_loudness`、10 曲): RMS −16.2〜−14.7 dBFS (前 −16.1〜−14.7)、ばらつき 1.45 dB (前 1.39、上限 1.5)、peak −1.0。CLI で描画した seed 1〜8: RMS −15.4〜−14.7、モノラル化 −0.25〜−0.57 dB
- `melodicdubstep_sound` (seed 1、トラック単体): ウォブルの >4 kHz −22.8 dB (上限 −12)、200 Hz〜2 kHz は sub との比 −1.3 dB (下限 −5)

聴く場所: seed 6 の drop 1 (17〜32 小節。20 小節がベースだけ、28 小節が 1 小節の応答)、drop 2 (65〜80 小節。毎小節の最後の 1 拍が応答、75〜76 小節がベースだけ)、drop 3 (97〜112 小節。偶数小節の後半 2 拍・奇数小節の最後の 1 拍が応答、108 小節がベースだけで後半 2 拍は打楽器も抜ける)。seed 2 の 40・44 小節 (1 小節の応答。40 小節は上物を抜き、後半 2 拍は打楽器も抜けてグロウルとサブだけ)、drop 2 (65〜80 小節、72 小節)。

見送ったもの (提案):

- フォルマントのフィルタ (母音 2〜3 本の BP を母音の表で動かす): `crates/core` の synth のフィルタに BP を並べる変更になり小さくないので、BP + レゾナンス + LFO で代えた。足すなら `FilterMode::Formant` と母音の位置 (0〜1) の `filter.vowel` をオートメーションできる形
- 歪み → フィルタの順: synth の中のフィルタはエフェクト (drive) より前に固定。fx に LFO 付きのフィルタ (`filter` の fx に sync の LFO) を足すと順を入れ替えられる
- ピッチベンドのダイブ・フィル: 今のグライド (30 ms) だけ。応答の最後に 1 オクターブ下げるベンドは `ModDst::Pitch` を env2 で掛ければ作れるが、サブと音程がずれるので見送り

### シンセウェーブ (2026-12 追加、`crates/genres/synthwave/src/synthwave.rs`)

音程のあるパートとシンセタムは `synthwave.rs` の `tracks` で作る (テクノ・ディープハウス・ダブステップと同じ形)。ドラムと変わり目の FX は sound.rs の共通の作り方にキット `retro` を当てる。他のジャンルと音源を共有しない。出典は [genres.md](genres.md) 5e の S1〜S4。EQ はすべてカット。

| パート | 音源 | チェーンの要点 |
|---|---|---|
| kick | キット retro (57 Hz で終わる短く締まったキック)。主音へ tune (-1〜+1) | 他のジャンルと同じ |
| clap (2・4 拍) | キット retro の**スネア** (ゲートリバーブ、下)。tone 0.55、音量 0.3 | EQ (HP 150 Hz、5 kHz -3 dB)、ルーム (mix 0.18) |
| bass | `synth_bass` (saw + 1 オクターブ下の矩形波、LP 600〜800 Hz + フィルタエンベロープ)、音量 0.36。16 分の同じ強さの連打 / オクターブ | EQ (HP 35 Hz、300 Hz -2 dB)、サイドチェイン 8 dB (0.3 拍で戻す)。中央 |
| pad / pad2 | `synth_pad` (saw × 4 + 薄い矩形波、LP 2 kHz) / LP 3.5 kHz の 1 オクターブ上 | Juno 風のコーラス (mix 0.45)、ホール (size 0.8、mix 0.28。pad だけ)、キックで duck、幅 1.3 / 1.5 |
| chords | `synth_brass` (saw × 2 + パルス、フィルタの開き)。`swstab_push` / `swstab_eight` / `brass` | EQ (HP 200、3 kHz -2 dB)、コーラス 0.3、サイドチェイン 5 dB、付点 8 分のディレイ (mix 0.18) |
| arp | `synth_arp` (パルス 0.3 のプラック)。16 分の上行 / 8 分 | EQ (HP 300、3.5 kHz -2 dB)、交互のパン 0.3、付点 8 分のディレイ (帰還 0.45、mix 0.25) |
| lead | `synth_lead` (saw + わずかにずらした矩形波、モノのグライド 60 ms、0.3 秒後から 5 Hz のビブラート) | EQ (HP 250、3.5 kHz -2 dB)、付点 8 分 / 4 分のディレイ、ホール (size 0.85、mix 0.25) |
| lead2 / keys | `synth_keys` (DX7 風のエレピ: 比 14 の FM の鐘を頭だけ + サインの胴) の短い変種 / そのまま | lead2: 6 kHz の高域シェルフ -3 dB。keys: コーラス 0.3、ディレイ、ホール 0.3 |
| vox | `synth_brass` を柔らかく (立ち上がり 0.15 秒、LP 1.4 kHz) | 6 kHz -2 dB、コーラス、ディレイ |
| hat / ohat | キット retro、ストレートの 16 分 (`sw_hat` は 2 小節目の終わりに 32 分のフリック) | 共通 |
| toms | キット retro のタム (tune -12、大きく音程が落ちる)。フィル `fill_sw_tom` の度数で音高を下げる | EQ (HP 70)、ノートごとのパン 0.4、ルーム (mix 0.2) |
| perc | タンバリン風 (キット retro のハットを tone 0.8・decay 1.6)。`perc_sw` (2・4 拍の周り) / `perc_sw2` (8 分の裏) | 共通 |

ゲートリバーブのスネア (`synth.rs` の `DrumVoice` の `gate`): 80 年代は人工のリバーブにノイズゲートを掛けて尾を急に切った。ここではリバーブ + ゲートのエフェクトを足さず、スネアの声の中で作る: ノイズの尾をほとんど減衰させずに保ち (時定数 0.5 秒)、`GATE_SEC` (0.2 秒 × `decay`) から時定数 12 ms で胴とノイズを一緒に急に下げる。単体の描画 (`synthwave_sound`): 頭 (0〜30 ms) -20.3 dB、100〜180 ms -24.6 dB (頭の -4 dB)、300 ms 以降 -136 dB。キット retro は basic と同じ種類で RMS ±5 dB 以内 (`new_sounds_sane`)。

音色の高域 (seed 1、曲の中のトラック単体。>4 kHz の割合 / 3.2〜8 kHz の 1/3 オクターブ帯の山): bass -32.3 / -3.2 dB、chords -21.8 / -2.9、arp -14.2 / -2.3、lead -14.0 / -2.2 (回帰テストは音程のあるパートの山 0 dB 以下、bass・lead の >4 kHz -12 dB 以下)。

見送ったもの:

- ゲートリバーブをエフェクト (リバーブ + ゲート) で作ること: エンジンにゲートの fx が無い。スネアの声の中で作る方が小さい変更で、他のキットの PCM も変わらない。
- テープの揺れ (ワウ・フラッター)・ビットクラッシュした 80 年代のデジタルリバーブ: エンジンの追加が要る。
- 128〜140 BPM の速いアウトラン: テンポの帯を DJ の繋がりで決めたため (genres.md 5e.1)。
- ボーカル (シンセポップ): 方針どおり器楽だけ。

### ニューディスコ (2026-12 追加、`crates/genres/nu-disco/src/nudisco.rs`)

音程のあるパートは `nudisco.rs` の `tracks` で作る (シンセウェーブ・ディープハウスと同じ形)。ドラムと変わり目の FX は sound.rs の共通の作り方にキット `disco` を当てる。他のジャンルと音源を共有しない。出典は [genres.md](genres.md) 5f の D1〜D6。EQ はすべてカット (トラックもブーストしない)。

| パート | 音源 | チェーンの要点 |
|---|---|---|
| kick | キット disco (少し長めで丸いキック、終点 55 Hz)。主音へ tune (-1〜+1) | 他のジャンルと同じ |
| clap (2・4 拍) | キット disco のクラップ (1.3 kHz、フラム 3 枚の太いもの) | 共通 |
| bass | `disco_bass` (パルス 50% + saw 0.3 + サブ 0.35、ノイズの短いアタック、LP 420〜520 Hz を 2 オクターブのエンベロープで 0.1 秒だけ開く。グライド無しのモノ)、音量 0.36。オクターブを跳ねる型 | EQ (HP 35 Hz、300 Hz -2 dB)、サイドチェイン 7 dB (0.3 拍で戻す)。中央 |
| pad / pad2 | `disco_strings` (saw × 4 のデチューン、LP 2.8 kHz、立ち上がり 0.25 秒、遅れたビブラート) / LP 4 kHz の 1 オクターブ上 | pad: EQ (HP 220、300 Hz -2 dB)、ホール (size 0.7、mix 0.22)、キックで duck、幅 1.3。pad2: 7 kHz -3 dB、幅 1.5 |
| chords | `disco_clav` (パルス 25% の短い減衰、フィルタの頭のはじき)。`nd_comp_off` / `nd_comp_16` / `nd9_push` (`follow: chord_near`) | **チェーンの頭のローパス** (ヴァースで 0.7 → 9 kHz、ドロップで 16 kHz)、EQ (HP 200、3 kHz -2 dB)、フェイザー (8 拍周期、mix 0.25)、サイドチェイン 6 dB、付点 8 分のディレイ (mix 0.15) |
| gtr | `disco_gtr` (Karplus-Strong の撥弦 + ピックのノイズ、レゾナンスの強い LP 1.5 kHz を 1 拍周期の LFO で ±1 oct = オートワウ。バンドパスでは単体の RMS が -46 dB と小さすぎた (`new_sounds_sane`))。`nd_gtr16` / `nd_gtr_skank` (`follow: chord_near`、1 オクターブ上) | チェーンの頭のローパス (ヴァースで 0.9 → 9 kHz)、EQ (HP 300、3.5 kHz -2 dB)、サイドチェイン 4 dB、8 分のディレイ (mix 0.12)。相手のギターがいないので `stereo` がコーラスとパン 0.3 |
| arp | `disco_strings` の立ち上がりを速く (10 ms)。駆け上がり `fill_nd_run` (16 分) / `fill_nd_run32` (32 分) | EQ (HP 250、3.5 kHz -2 dB)、サイドチェイン 3 dB |
| lead | `disco_vox` (saw + わずかにずらした矩形波、LP 1.4 kHz レゾナンス 0.55、頭だけ 1 oct 開く「ワゥ」。3 声) | EQ (HP 250、4 kHz -2 dB、LP 5 kHz)、8 分 / 付点 8 分のディレイ、小さいルーム (size 0.55、mix 0.15) |
| lead2 / keys | `disco_keys` (比 1 の FM + 三角波の胴、頭だけ変調を深く、強く弾くほど明るい) の短い変種 / そのまま | lead2: 6 kHz -3 dB、8 分のディレイ。keys: 3 kHz -2 dB、付点 8 分のディレイ、ホール 0.25 |
| vox | `disco_strings` を柔らかく (立ち上がり 0.3 秒、LP 2.2 kHz)、音量 0.22 | 6 kHz -2 dB、付点 8 分のディレイ |
| hat / ohat | キット disco の明るいハット。16 分に軽いスウィング (54.7 / 56.3 %)、8 分裏のオープンハット | 共通 |
| perc | コンガ (キット disco のタム、tune +2) / タンバリン (ハット、tone 0.75・decay 1.8) / カウベル。`perc_disco` (コンガ) / `perc_disco2` (タンバリン) / ハウスの型 | 共通。スウィングあり |

フィルタのループ (フレンチ・タッチ): 鍵盤の刻みとギターはチェーンの先頭に固定のローパス (`filter`、16 kHz) を置き、ヴァースで `fx.filter.cutoff` を sweep して開いていく。ドロップは 16 kHz で hold (開き切り)。パッドは音源のローパスをヴァース 1.8 kHz / ドロップ 2.4 kHz (山のブロックは共通の処理で開く)。サイドチェインのポンプはベース 7 dB・鍵盤 6 dB・ギター 4 dB・パッドの duck 0.5。

強弱とフィルタの動き (`sound/expression.rs`) との関係: トラック名が共通 (`vary::role`) なので、ベース・鍵盤・ギター・駆け上がり・リード・鍵盤の主題に役割どおりの強弱、ハット・パーカッションにスウィングの上の強弱 (8 分裏 79・16 分 56 前後) が付く。フィルタの LFO は、チェーンの頭のフィルタ (`fx.filter.cutoff`) を開いていくセクション (ヴァース) では掛けない (`filter_lfo` が `fx.filter.cutoff` のスイープも「カットオフが動く配置」として数える。この名前を動かすのはニューディスコの鍵盤・ギターと、LFO の対象でないスネアだけなので、他のジャンルは変わらない)。ギターは音源のワウの LFO があるので LFO を足さない。取り込み後の音量は 10 曲で RMS -16.3〜-15.4 dBFS (ばらつき 0.90 dB)、peak -1.0 で、マスターは 1.15 倍のまま。

9 度の扱い: `chord_near` で度数 9 は最低音の 2 オクターブ目に置かれ (score.rs の `degree_to_midi`)、トップノートが 9 半音跳んだ (`chord_parts_move_smoothly`)。`nd9_push` は 9 度を `2` (最低音から 1 オクターブの中の非構成音 = 内声の 9 度) で書く。短 9 度になる小節がある配置は 7 度までの `nd9_push7` (`deephouse::safe_ninths` に接頭辞の引数を足して共用。ディープハウスの出力は不変)。

音量: マスター 1.15 倍 (`master_volume`)。1.0 では 10 曲の RMS が -17.9〜-16.9 dBFS で下限を割った。

キット disco は basic と同じ種類で RMS ±5 dB 以内 (`new_sounds_sane`)。

音色の高域 (seed 1、曲の中のトラック単体。>4 kHz の割合 / 3.2〜8 kHz の 1/3 オクターブ帯の山): bass -25.0 / -2.1 dB、chords -21.3 / -3.4、gtr -13.2 / -2.2、arp -15.4 / -2.5、lead -15.4 / -2.6 (回帰テストは音程のあるパートの山 0 dB 以下、bass・lead の >4 kHz -12 dB 以下)。

音量 (`nudisco_loudness`、10 曲): RMS -16.3〜-15.4 dBFS (ばらつき 0.91 dB)、peak は全曲 -1.0 dBFS。

lead の高域の調整 (`nudisco_sound`): 最初はバンドパス 1.2 kHz + 1 オクターブ上の矩形波で、>4 kHz が -10.7 dB (基準 -12 dB を超えた)。高域シェルフ -3 dB (-10.9)・チェーンの LP 5 kHz (-11.3)・矩形波をユニゾン側 (+0.1 半音) に (-11.9) と下げ、最後にフィルタをレゾナンスの強いローパスにして基準に入った (バンドパスは上の裾が残る)。EQ のブーストは使っていない。

見送ったもの:

- 本物のトークボックス・声ネタ (サンプル): 方針どおり合成だけ。フォルマントのフィルタもエンジンに無い (ダブステップと同じ)。
- ストリングスのヒット (短い和音の「ジャン」) [D3]: 駆け上がりと白玉で足りると判断。
- ハウスの `lead_alt` (主旋律の音色替え): ニューディスコはサビ以外で lead が鳴らない (genres.md 5f.6)。
- シェイカーのサイドチェイン [D3]: パーカッションはサイドチェインしない共通の作り方のまま。

### サイケデリックトランス (2026-12 追加、`crates/genres/psytrance/src/psytrance.rs`)

音程のあるパートは `psytrance.rs` の `tracks` で作る (ニューディスコ・シンセウェーブと同じ形)。ドラムと変わり目の FX は sound.rs の共通の作り方にキット `psy` を当てる。出典は [genres.md](genres.md) 5g の P1〜P6。トラックの EQ はカットが主で、ブーストはリード・ロングトーンの 3 kHz +2 dB (テクノ・ディープハウスのリードと同じ「存在感」の山) だけ。マスターの EQ はブーストしない。

| パート | 音源 | チェーンの要点 |
|---|---|---|
| kick | キット psy (52 Hz で終わる速い掃引、クリック多め、-20 dB まで 130〜175 ms)。主音へ tune (-6〜+5) | 他のジャンルと同じ |
| clap (2・4 拍) | キット psy の乾いたクラップ (1.2 kHz) | 共通 |
| bass | `psy_bass` (saw + サブ 0.3、LP 100〜130 Hz を 4.5 oct のエンベロープで 40 ms だけ開く、D 0.12 S 0.3、モノ)、音量 0.55。KBBB (`bass_psy`) / KBB (`bass_psy_prog`) / 8 分裏 | EQ (HP 35 Hz、300 Hz -2 dB)、浅いサイドチェイン 3 dB (キックと重ならない型なので検出の保険)。中央 |
| pad | `techno_drone` / `dark_pad` / `dub_air_pad` (曲ごと。音量は先頭の候補に揃える倍率 1.0 / 0.84 / 0.86) | EQ (HP 200、250 Hz -3 dB、LP 6 kHz)、ホール (size 0.85、mix 0.28)、キックで duck、幅 1.3 |
| arp (主のシーケンス) | `psy_acid` ×2 / `psy_fm` / `techno_fm_pluck` (倍率 1.0 / 1.13 / 1.18)。`psy_seq` (主音の刻みに 3・5・8 度) / `psy_seq2` (休符のゲート) / `psy_seq3` (3 音の周期) | EQ (HP 180、3.5 kHz -2 dB)、サイドチェイン 4 dB、付点 8 分 (時々 8 分) のディレイ。ヴァースでカットオフを 350 Hz → 2.4 kHz、ドロップは 8 小節ごとに 525 Hz → 3.1 kHz を開き直す |
| chords (副のシーケンス・掛け合い) | 主と違う音色 (アシッド ↔ FM)、カットオフ ×1.5。`psy_call` / `psy_call2` / `psy_gallop` | EQ (HP 250、3.5 kHz -2 dB)、音ごとに左右 (`notepan` 0.4)、サイドチェイン 5 dB、ディレイ (mix 0.28) |
| lead | `psy_lead` / `psy_acid` の 2 声 (LP 900 Hz・reso 0.6) / `psy_fm` (曲ごと) | EQ (HP 220、3 kHz +2 dB)、サイドチェイン、ディレイ、ホール 0.16 |
| lead2 | `psy_lead` を明るく短く (LP 2.6 kHz、D 0.2 S 0.1)、音量 0.2 | 8 kHz -2 dB、8 分のディレイ |
| keys | `techno_keys` / `dub_bell_keys` (カットオフ ×0.85。他のジャンルと音源を共有しないため) | 600 Hz -2 dB、ディレイ、ホール 0.32 |
| vox | `techno_vox` (カットオフ ×0.85) | ディレイ、リバーブ 0.22 |
| zap | `psy_zap` (比 2 の FM の音程を 2 オクターブ上から落とす)、音量 0.07、右 0.3。ドロップの 4 小節目の 4 拍目 (`fx_psy_zap`) | EQ (HP 400、6 kHz -3 dB)、付点 8 分のディレイ (feedback 0.5) |
| orch (合いの手) | `psy_zap` (音量 0.12、`follow: chord`) | EQ (HP 300、6 kHz -2 dB)、サイドチェイン。展開の直前の合いの手をズワップで打つ |
| hat / ohat / shaker | キット psy。キックの間の 8 分裏のオープンハット。山のブロックにシェイカーの 16 分 (テクノと同じ) | 共通 |
| perc | 高いタム (tune +5) / リム / 低いタム (tune -3)。`perc_psy` (16 分のシンコペーション) / `perc_psy2` (ギャロップ) / テクノの型 | 共通 |

音量: マスター 1.35 倍 (`master_volume`)。1.15 では 10 曲の RMS が -18.1〜-16.9 dBFS で下限を割った (短く切れるキックとベースで隙間が多い)。ベースの音量も 0.42 → 0.55。

音量 (`psytrance_loudness`、10 曲): RMS -16.1〜-15.0 dBFS (ばらつき 1.18 dB)、peak は全曲 -1.0 dBFS、モノラル化 -0.80〜-0.25 dB。examples の選定の 12 曲 (seed 1〜12) は RMS -16.1〜-15.0 dBFS。

キット psy は basic と同じ種類で RMS ±5 dB 以内 (`new_sounds_sane`)。プリセット 5 種も同じテストで既存の近い音と ±6 dB (サステインの短い `psy_bass` は `techno_acid`、`psy_zap` は `orch_hit` と比べる。最初はサステイン 0 で -36 dB と小さすぎたので、`psy_bass` を S 0.3、`psy_zap` を D 0.35 S 0.1 にした。曲の中は 16 分で切れるので形は変わらない)。

上物の型 (`uppers::TABLE`): `psy_bass` (丸い・硬い)、`psy_acid` (鳴き・暗い・滑る)、`psy_fm` (金属・柔らか)、`psy_zap` (金属・長い)。「短い」(サステイン 0) は -8.7 dB 小さく、倍率で揃えると peak が上限を超えたのでやめた。主旋律の層 (`lead_layers`): オクターブ上の `psy_lead`・FM の重ね・`techno_fm_pluck` のアタック・ノイズのクリック。FM の芯に FM の重ねは位相が揃って +1.9 dB になるので相性の表で外した。

曲ごとの違い (`sameness_report`、100 曲): 一致率の最大 0.65 (他の 10 ジャンルは 0.61〜0.67)。主旋律の音色 24 種 (最頻 9%)、パッド 10 種・主のシーケンス 10 種・副のシーケンス 7 種・鍵盤 7 種、チェーンは pad 35・arp 36・chords 84 通り。進行は 12 種 (最頻 14%) で、直近 5 曲と同じ進行が 39% (テクノ 47% と同じく 1 和音の持続が様式なので少ない。選び直しで 4%)。

見送ったもの:

- フリギア・ドミナント (スケールの追加が要る)、映画の台詞のサンプル (合成だけの方針)、24 dB/oct のフィルタ・LFO のサンプル&ホールド (new_genres.md 5 章の 10・12)。
- ブレイクの後半の 8 分裏のハット (ハウス系の扱い): サイのブレイクは長く静かなのでトランスと同じく入れない。

#### サイの音色の横展開 (2026-12)

サイケデリックトランスで足した音を、合う既存のジャンルの候補に足した (新しい仕組みは作らず、既存の候補の表に行を足しただけ)。音量の倍率は同じフレーズのソロの RMS を元の候補に揃える (`new_presets_level_matched` の `NEW_PRESETS` に 3 行)。

| ジャンル | 役割 | 足した候補 | 倍率 | 候補の表 |
|---|---|---|---|---|
| テクノ | アルペジオ | `psy_acid` (16 分のアシッド) | 0.62 (`peaktime::PSY_ACID_GAIN`、techno_pluck 比 +4.2 dB) | `peaktime.rs` の `preset:techno` の arp (techno_pluck / techno_fm_pluck / psy_acid) |
| テクノ | パーカッション | `perc_psy` (トライバルの 16 分のシンコペーション) | — | `Kit` の perc (perc_techno / ride_eighths / perc_psy)。型は compose/arrange.rs の共通の表に移した |
| トランス | ベース | `psy_bass` (`Bass::PsyRoll`、浅いドライブ・サイドチェイン 8 dB) | 1.51 (`PSY_ROLL_GAIN`、trance_rolling_bass 比 -3.6 dB) | `choose` の Trance の bass (rolling ×2 / acid / psy) |
| トランス | アルペジオ | `psy_fm` (`Arp::PsyFm`、4 声) | 0.55 (`PSY_FM_ARP_GAIN`、trance_pluck 比 +5.2 dB) | `choose` の Trance の arp (pluck ×2 / bell / psy_fm) |
| ハウス | パーカッション | `perc_house3` (サイのトライバルの型を 2 小節に) | — | piano-house のパーカッションの候補 (perc_house / perc_house2 / perc_house3) |

上物の型 (`uppers::TABLE`) は psy の行が (track, preset) で引くので、テクノの arp の `psy_acid`・トランスの bass の `psy_bass`・arp の `psy_fm` にもそのまま型が付く。

譜面が変わったのはハウス・テクノ・トランスだけ (10 ジャンル × seed 1・2・3・7・11・42 と明るさ 1 / 5 と --after の 90 曲で、ハウス 3・テクノ 7・トランス 4 曲が変わった。乱数の引き方は変えていないが、候補の数が増えたので選ばれる音色・型が変わる)。他の 7 ジャンルとサイの譜面、examples / fixtures の PCM は同じ。新しい音が出る曲の音量 (render): テクノ seed 2 / 11 / 42 (psy_acid) -15.6 / -15.4 / -16.6 dBFS、トランス seed 1 / 3 (psy_bass) -16.0 / -14.8・seed 2 (psy_fm) -15.8、ハウス seed 7 (perc_house3) -16.7、peak はどれも -1.0 dBFS。

効果音 (`psy_zap`) は EDM・トランスには足していない: 両方とも合いの手の orch はオケヒ (`orch_hit`) が型で、ドロップに別の効果音のトラックを足すのは新しい置き場所になるため。

### プログレッシブハウス (2026-12 追加、`crates/genres/prog-house/src/proghouse.rs`)

音色は旧 4 ジャンルと同じ音色の型 (`SoundDef::classic`) で、既存のプリセットだけで作る (新しいプリセット・キットは無し)。展開はヴァース・ビルド・ドロップのフックでプラックのコードのフィルタを開いていく ([genres.md](genres.md) 5h.2)。マスターの EQ はブーストしない。

| パート | 音源 | チェーンの要点 |
|---|---|---|
| kick / clap / hat | キット house (主音へ tune -1 / 0)。ハットは暗め (tone 0.55、LP 12 kHz、音量 0.18) | 共通 |
| bass | トランスのローリング ×2 / saw のプラック (`Bass::TranceRolling`・`SawPluck`)。トレシーロ・裏の 16 分・付点 8 分・ローリング | 共通 (サブを重ねる) |
| chords | `Chords::Pluck` (pluck、ユニゾン 4、LP 900 Hz + フィルタのエンベロープ)、`pluck` の 3+3+2 の刻み | 深いサイドチェイン 9 dB、ディレイ (付点 8 分が 2/3)。カットオフをヴァース 250 → 800 Hz、ビルド 800 → 1.8 kHz、ドロップの前半 1.8 → 6 kHz |
| arp | トランスのプラック ×2 / ベル | ヴァースの後半から 600 Hz → 1.5 kHz、ビルドは共通 (1.5 → 7 kHz)、ドロップの後半は 3.5 kHz |
| pad | 暖かいパッド / スウィープパッド、高域のパッド 0.6 | ヴァースは LP 1.8 kHz、ポンプ 0.55 |
| lead | supersaw ×2 / トランスのリード (重ねの層はトランスの `lead_layers`) | 共通 |
| lead2 | `trance_pluck` (A 1 ms D 0.3 S 0 R 0.2、4 声)、音量 0.16 | 共通 |
| keys | `rhodes` (D 1.6 S 0.15 R 0.6、6 声)、音量 0.3。ヴァースの予告・ブレイクの主題 | 共通 (ジャンルごとに別の音源。`melody_parts_per_genre`) |
| vox | `string_pad` (A 0.1 S 0.9 R 0.4)、音量 0.18 | 共通 |

音量: マスター 1.25 倍。1.15 では 10 曲の RMS が -16.7〜-15.1 dBFS、1.2 では examples の選定の 12 曲のうち seed 10 (32 小節のブレイク・16 小節のイントロとアンビエントのアウトロ) が -17.2 dBFS で下限を割った。

音量 (`proghouse_loudness`、10 曲): RMS -16.1〜-14.4 dBFS (ばらつき 1.68 dB。長いブレイク・イントロの有無で差が出る)、peak は全曲 -1.0 dBFS、モノラル化 -0.85〜-0.54 dB、NaN 0。examples の選定の 12 曲 (seed 1〜12) は RMS -16.9〜-14.4 dBFS (静かな区間の長い曲ほど低い。範囲には入るが幅は 2.5 dB)。

### ハードスタイル (2026-12 追加、`crates/genres/euphoric/src/euphoric.rs`)

主役はキック。音程のあるパートは `euphoric.rs` の `tracks` で作る (サイケデリックトランスと同じ形)。マスターの EQ はブーストしない (キックの 800 Hz の持ち上げはトラックの EQ)。

**キックの音作り**

- 新しいキット `hard` (`crates/core/src/synth.rs` の `builtin_kit`): 50 Hz で終わり、掃引を大きく遅め (sweep 11・pitch 0.03 秒。頭の「トーン」が落ちる)、胴を強く歪ませる (tanh の drive 6、矩形に近い倍音の尾)。尾は -20 dB まで約 0.3 秒 (150 BPM の 1 拍 0.4 秒の中で切れる。`euphoric_shape`)。クラップは厚く広く (big room 寄り)、タムは低い。変種の表は big room と同じ。
- キットの中の tanh の後に、トラックで **非対称のハードクリップ** (`hardclip` プラグイン、drive 2・ceiling 0.55・bias 0.08。偶数次の倍音で硬さを足す) と 800 Hz +3 dB (`euphoric::mixed`)。歪みを 2 段 (tanh → ハードクリップ) に分けたのは、tanh だけでは頭が丸く、ハードクリップだけでは尾の音程が汚れるため。
- 尾の音程は `KickTune::Root(31.35)` で曲の主音に合わせる (キットの終点 50 Hz から最短)。コードの根音には追従しない (ノートごとの音程は未実装)。
- 音量はキットの RMS が basic の ±5 dB 以内 (`new_sounds_sane`)、トラックの音量 0.5、`ghost` は使わない (ブレイクはポンプさせない)。

| パート | 音源 | チェーンの要点 |
|---|---|---|
| kick / clap / hat | キット `hard` (主音へ)、ハット tone 0.7・音量 0.17 (オープン 0.18) | キック: 共通の EQ → ハードクリップ → 800 Hz +3 dB |
| bass | リバースベース: `reese` を元に A 110 ms・S 1・R 12 ms、LP 500〜700 Hz (曲ごと) | ハードクリップ (drive 3・ceiling 0.6) → LP 4 kHz、浅いサイドチェイン |
| chords | `supersaw` 9 声 (detune 0.28、LP 4.5 kHz)、2 分の再打 / 8 分裏のスタブ (`hs_chord`・`hs_chord_off`) | 深いサイドチェイン 9 dB、幅 1.5。残響はパッドに任せる |
| pad / pad2 | 暖かいパッド / 山のブロックで `air_pad` (1 オクターブ上) | ホール、キックでダッキング |
| arp | `pluck` (A 1 ms・D 0.2、LP 2 kHz) | 交互のパン、付点 4 分のディレイ |
| lead | `supersaw` 9 声 (detune 0.32) 2/3 / `bigroom_lead` 1/3 | 3 kHz +2 dB、軽い drive、ディレイ、ホール |
| lead2 | `supersaw` 5 声 (オクターブ上の重ね) | 高域を少し切る |
| keys | `grand_piano` (D 2.5・R 0.6)。ブレイクの静かな主題 | ディレイ、ホール |
| vox | `choir_pad` (A 0.15) | ホール |

音量: マスター 0.92 倍。キックとベースが全体のエネルギーの大半 (トラック別の計測で全体比 -2 dB・-5 dB) を占め、どちらも 4 kHz より上がほぼ無いので、最初の版 (キック 0.6・ベース 0.42・ハット 0.13) はマスターの 4〜22 kHz が -16.1〜-15.9 dB で `master_highs` の下限 (-15.9 dB) を割った。マスターでは足さず、キックを 0.5・ベースを 0.36 に下げ、ハットを明るく大きく (tone 0.7・0.17、オープン 0.18) して -14.9〜-14.6 dB にした。RMS も下がるので上限 (-14 dBFS) との余裕が増えた (seed 21・22 は -14.2 → -14.7 dBFS)。`euphoric_loudness` (12 曲): RMS -16.1〜-14.9 dBFS (ばらつき 1.20 dB。長いブレイクのある曲ほど低い)、peak -1.0 dBFS、モノラル化 -0.47〜-0.32 dB、NaN 0。

**横展開の候補** (提案のみ、未実装): キット `hard` のキックとトラックのハードクリップを EDM の big room 寄りの曲の候補に、リバースベース (`bass_rev*`) をトランス・EDM のビルド / 2 回目のドロップの候補に。

### J-core (2026-12 追加、`crates/genres/j-core/src/jcore.rs`)

音程のあるパートの主役は音源プラグイン `fm4` (4 オペレータ FM)。音色はジャンルのファイルの関数 (`fm_epiano`・`fm_bell`・`fm_bass`・`fm_brass`・`fm_lead`) で、譜面には `inst: {type: fm4, …}` (既定値と違う値だけ) が出る。パッド・高域のパッド・ロングトーンは既存のシンセ、ドラムはキット `gabber` か `break` (曲ごと。下の「音色・キットの追加」)。マスターの EQ はブーストしない。

**fm4 に足したもの** (`crates/plugins/inst-fm4`。既定値では足す前と同じ出力、既存のテストはそのまま通る):

- `key_scale` (0〜1、既定 0): C4 より高い音で変調の深さに (周波数 / C4)^(−key_scale) を掛ける。ベル・エレピの高音が硬く (耳に痛く) なりすぎない。
- `vib_depth` (半音、既定 0)・`vib_rate` (Hz、既定 5.5): 全オペレータの音高を揺らすビブラート。位置は曲頭からのフレームで決まる (ブロックの長さに依らない。`fm4_key_scale_and_vibrato`)。
- デチューンは足していない (比率を 1.004 などにすれば済む)。ベロシティ感度も足していない (レベルにベロシティが掛かるので、弱い音ほど変調が浅く暗くなる)。

| 音色 | algo | 要点 |
|---|---|---|
| `fm_epiano` (keys) | 5 | (比率 14 のティン → 胴) + (胴の倍音)。ティンは 0.35 秒で消える。key_scale 0.5、8 声 |
| `fm_bell` (arp・lead2) | 5 | 比率 3.5 と 7.07 の非整数倍音、余韻 2 秒。key_scale 0.6、6 声 |
| `fm_bass` (bass) | 5 | フィードバック 0.45 の鋸歯に近い芯、変調は 0.18 秒で落ちる (頭だけ明るい) + 1 オクターブ下のサイン、2 声 |
| `fm_brass` (chords・lead の 1/3) | 5 | 変調がキャリアより遅く立ち上がる (30 ms。吹き込み)。2 対を 1.004 倍ずらして厚く。対の中の比率は揃える (対の中でずらすと差の周波数 20 Hz 前後の側帯波が出て、高い音で基音より下に -17 dB 出た)、6 声 |
| `fm_lead` (lead の 2/3) | 4 | ((フィードバックの鋸歯 → 2 倍) + 1 倍) → キャリア。ビブラート 0.12 半音・5.5 Hz、2 声 |

fm4 は左右に同じ音を出すので、コード・アルペジオ・重ね・鍵盤はコーラス (mix 0.7) と幅 1.8 で広げる (リードは中央のまま)。fm4 にはフィルタが無いので、共通の編曲が置くフィルタのオートメーション (`filter.cutoff` など) は譜面の仕上げで外す (`Builder::finish`。登録簿の音源のトラックだけ。シンセのトラックは変わらない)。

**エイリアシング** (`jcore_fm_presets`): 単音を 0.5 秒描画し、20 Hz〜いちばん低い成分の 0.9 倍の帯域のパワーの全体比を測った。

| 音色 | A5 (81) | A6 (93) | A7 (105) |
|---|---|---|---|
| epiano | -110.8 dB | -122.3 dB | -129.5 dB |
| bell | -110.6 dB | -121.4 dB | -98.4 dB |
| brass | -81.5 dB | -88.4 dB | -95.7 dB |
| lead | -83.7 dB | -85.4 dB | -84.2 dB |
| bass (A1・A2・A3) | -44.0 dB | -52.8 dB | -77.1 dB |

どれも -40 dB 以下 (fm4 の、側帯波がナイキストの 0.45 倍を超えない深さに抑える仕組みで足りている)。ベースの低い音の -44 dB はサブのサインの下の成分 (立ち上がりの過渡) で、折り返しではない。

#### 音色・キットの追加 (2026-12-15、docs/preset_plan.md 4 章の jcore)

計測 (`preset_census`) でベース・コード・アルペジオ・鍵盤・重ねが「2 曲で同じ音色の確率 100%」(fm4 が 1 音色ずつ、曲ごとの揺らぎも無し)、
キットは bigroom と共有だったので、fm4 の音色を 7 つ足してパートごとの候補 (`BASS`・`CHORDS`・`BELLS`・`KEYS` とリード) から選び、
fm4 の値を曲ごとに揺らし、キット `gabber`・`break` とブレイクビーツの型を足した。乱数はどれも新しい系列
(`jcore-fm-<パート>`・`jcore-fm-lead`・`jcore-drums`) で、ほかのジャンルの譜面は変わらない。

| 音色 | 使う所 (重み) | algo | 要点 | 音量の倍率 |
|---|---|---|---|---|
| `fm_bass_slap` | bass 0.3 | 5 | DX のソリッドベース: (帰還 0.6 の鋸歯 → 胴) + (比 2 の 0.08 秒の打撃 → 頭のアタック)。サブ無し | 0.85 |
| `fm_bass_round` | bass 0.3 | 7 | 浅い変調の胴 + 1 オクターブ下のサイン + 薄い 2 倍 (オルガン寄りの太さ) | 1.15 |
| `fm_organ` | chords 0.3・keys 0.3 | 8 | 4 つともキャリアの比 1・2・3・4 の加算 (ドローバー風)。立ち上がり 3 ms・リリース 60 ms | 1.45 (chords)・2.6 (keys) |
| `fm_strings` | chords 0.3 | 5 | 帰還 0.35 の 2 対を 1.005 倍ずらす。立ち上がり 30〜60 ms (8 分のスタブでも頭が聞こえる)、ビブラート 0.08 半音 | 0.95 |
| `fm_marimba` | arp・lead2 0.35 | 5 | 比 4 の 50 ms の打撃 + 比 4 の倍音 (木琴の第 2 部分音) を短く、胴は 0.7 秒で消える。key_scale 0.6 | 2.0 |
| `fm_epiano_bright` | arp・lead2 0.25・keys 0.3 | 5 | `fm_epiano` の比 14 のティンを深く (0.35) 長く (0.6 秒)、胴の倍音を少し足す | 0.7 (arp・lead2)・1.0 (keys) |
| `fm_square_lead` | lead 0.3 | 4 | 変調を全部 2 倍の比にして奇数倍音だけ (帰還の鋸歯も 2 倍の上なので奇数のまま)。中域が細く鼻にかかった矩形に近い音 | 0.9 |

既存の音色は先頭の候補 (bass `fm_bass` 0.4・chords `fm_brass` 0.4・arp / lead2 `fm_bell` 0.4・keys `fm_epiano` 0.4)。リードは今までの
選び方 (FM リード 0.65 / FM ブラス 0.35) を残し、そのうえで 3 割を `fm_square_lead` に替える (前の選び方の乱数の消費は変えない)。
音量の倍率はパートの刻み (ベル・マリンバは 16 分、ほかは 8 分) の 1 小節の RMS を A5・A6・A7 (ベースは A1・A2・A3) で平均して、
表の先頭と ±0.5 dB 以内に合わせた値 (テストの基準は ±1.5 dB。`jcore_fm_presets`)。短い音 (マリンバ・オルガンの鍵盤) は倍率が大きい。

| 音色 | 先頭との差 (倍率込み) | 折り返し A5 / A6 / A7 (ベースは A1 / A2 / A3) |
|---|---|---|
| fm_bass_slap | +0.1 dB | -78.8 / -79.7 / -79.0 dB |
| fm_bass_round | -0.0 dB | -44.6 / -53.1 / -80.6 dB (fm_bass と同じくサブのサインの下の過渡) |
| fm_organ (chords) | -0.1 dB | -114.1 / -116.9 / -125.4 dB |
| fm_strings | -0.1 dB | -79.6 / -85.0 / -90.6 dB |
| fm_marimba | +0.4 dB | -91 / -104 / -113 dB |
| fm_epiano_bright (arp) | +0.0 dB | -101.7 / -123.7 / -129.8 dB |
| fm_epiano_bright (keys) | -0.4 dB | 同上 |
| fm_organ (keys) | -0.1 dB | 同上 (chords と同じ) |
| fm_square_lead | +0.1 dB | -98.3 / -93.6 / -60.9 dB |

fm4 は左右に同じ音を出す (モノラル互換。広げるのは今までどおりトラックのコーラスと幅)。

高域のパッド (pad2) とロングトーン (vox) は既存のシンセのパッドから等確率で選ぶ (`PAD2`: air_pad 1.0・glass_pad 0.75・choir_pad 1.1、
`VOX`: string_pad 1.0・choir_pad 1.4・glass_pad 0.7。括弧は音量の倍率、単体の RMS を先頭と ±0.1 dB に合わせた。`jcore_pad_candidates`)。
ブレイクのスネア `brk` の部品の変種も専用の系列で選ぶ。

**fm4 の曲ごとの揺らぎ** (`jcore::vary_fm`。パートの音色を選んだのと同じ系列の続き): モジュレータのレベル (明るさ) ×2^±0.2、
全オペレータの減衰・リリース ×2^±0.15、帰還 ±0.06。キャリアのレベル (音量) と比率 (音色の骨格) は変えない。値は 0.001 に丸める。
音色の呼び名 (`fingerprint::timbre`) は fm4 の全パラメータのハッシュなので、揺らすと曲ごとに別の呼び名になる
(似かよりの検査の「音色」の次元では jcore の fm4 のパートは毎回「違う」に数える。preset_census の前後は揺らぎを止めて数えた)。

**キット** (`crates/core/src/synth.rs` の `builtin_kit`。キック: 終点 Hz・掃引・ピッチの時定数・減衰・クリック・歪み・音量):

| キット | キック | ほか |
|---|---|---|
| `gabber` | 62 Hz・10 倍・22 ms・0.1 秒・1.0・歪み 9・0.5、アタックの歪み 3.0 / 20 ms。強い歪みで胴が矩形に近いまま 0.1 秒余り続く「ドゥフ」。120 Hz 未満が -20 dB まで 275〜315 ms (bigroom は 420〜520 ms)、<60 Hz は bigroom より薄く 120〜500 Hz が厚い | 薄く高いクラップ (1.4 kHz)、明るいハット、短めのスネア |
| `break` | 55 Hz・6 倍・16 ms・0.1 秒・0.9・歪み 1.6・0.95、アタックの歪み 2.0 / 10 ms。タイトで短い (-20 dB まで 210〜235 ms) | 高めの胴 (215 Hz) で短いノイズ (75 ms) の明るいスネア (ゴーストノート向き)、乾いた短いハット (減衰 0.75 倍) |

キックの尾は主音に合わせる (jcore の `kit`: gabber は MIDI 35.1、break は 33 を基準に -6〜+5 半音)。共通のドラムはキット bigroom で
作られるので、jcore の `Hooks::tracks` でキット bigroom のドラムのトラックをまとめて替える (bigroom のジャンルは変えない)。

**低域** (`jcore_low_end`、ドロップの 4 つ打ちのキックごと、キックとベースだけを描画、<120 Hz): 裏 (キックの 1/2 拍後〜次のキック) の
「キックの尾 / ベース」と、頭 (1/4 拍) の「ベース / キック」。キット bigroom のままの曲 (同じ譜面のキックだけ bigroom に戻したもの) と比べた:

| | 裏の濁り | 頭のぶつかり |
|---|---|---|
| bigroom (前) | +5.1〜+8.3 dB | -8.9〜-16.0 dB |
| gabber (seed 4・5・7〜12) | +3.5〜+6.4 dB | -7.3〜-13.3 dB |
| break (seed 1・2・3・6) | -5.7〜-0.4 dB | -12.1〜-14.3 dB |

ガバキックは尾が長いが低域 (<60 Hz) が bigroom より薄いので、裏の濁りは前より小さい。頭のベースは前より 1〜8 dB 近い
(キックの低域が薄いぶん)。ベースのサイドチェインを 4 → 6 dB に深くしても頭のぶつかりは 0.2 dB しか変わらなかったので戻した。

## ベル系の高音 (2026-12)

要望: 「配信中にベル系の高音が耳痛かったと意見があり、自分もそう思ったので、今の音にローパスかけた方が良いかも。」

### 計測の方法 (`bell_report`・`bell_loudness`)

ベル系・金属系・きらきらした候補のトラック (lead・lead2・keys・arp・vox・pad・pad2・pluck・perc) を曲の中で描画し
(トラックの音量・チェーン込み、マスター前。`render_stems`)、次を出す。7 ジャンル × 5 曲 (`SEEDS`) + ハウス・トランスは
ベルが出る曲を拾うため 6 曲 (100〜105) を足した。

- 4 kHz / 8 kHz より上のエネルギーの全体比 (8 次の Butterworth のローパスを通した残りとの差)
- 3.2〜8 kHz の山: 1/3 オクターブ帯 (3.2・4・5・6.3 kHz) のうち 2.5〜3.2 kHz の帯より大きい分の最大 (正なら山がある)
- 鳴っている 10 ms の音量と、>4 kHz の量の lead との差 (曲中で主役か伴奏か)

### 洗い出し (前、ベル系と目安のリード)

| ジャンル | トラック | 音源 | MIDI | 音量 (lead 比) | >4k | >8k | 3.2–8k の山 |
|---|---|---|---|---|---|---|---|
| house | lead2 (主旋律の 1 オクターブ上、毎曲) | fm_bell | 74–103 | −11〜−15 dB | −0.8〜−0.9 dB | −1.2〜−2.5 dB | −1.5〜+8.0 dB |
| house | lead (ベル、1/4) | fm_bell | 71–86 | 主役 | −1.1 | −3.2 | +7.3 |
| edm | keys (ブレイクの主題、毎曲) | fm_bell | 70–84 | −1.7〜−2.7 (主役のセクションあり) | −1.5 | −4.0〜−4.3 | +3.5〜+3.7 |
| trance | arp (ベル、1/3) | fm_bell | 63–85 | −11〜−13 | −3.5 | −8.2〜−8.4 | +4.0〜+4.6 |
| eurobeat | keys (落ちサビの主題) | euro_piano | 59–86 | 主役 (+6〜+9) | −4.6〜−7.4 | −10.2〜−17.4 | +0.6〜+2.9 |
| trance / eurobeat / house | pad2 (高域のパッド) | glass_pad | 70–90 | −4.5〜−10 | −5.3〜−9.3 | −10.4〜−17.8 | −1.0〜−0.5 |
| edm | vox・pad | glass_pad | 57–80 | −3.9〜+1.9 | −11.2〜−19.0 | −22〜−32 | −1.0〜−2.6 |
| (目安) house | lead | house_piano / house_organ | 60–91 | 主役 | −11.4〜−25.7 | −23〜−36 | −1.9〜−3.7 |
| (目安) edm | lead | bigroom_lead | 65–87 | 主役 | −8.8〜−10.5 | −16.7〜−18.3 | −1.5〜−2.0 |
| (目安) trance / eurobeat | lead | supersaw 系 | 56–94 | 主役 | −7.0〜−11.8 | −13.8〜−19.3 | −0.7〜−1.1 |

fm_bell は比 3.5 の FM (変調指数 1.5 + env2 で頭 +3.0、1.5 秒かけて減る) でフィルタが無く、側帯波が 20 倍音近くまで伸びて
エネルギーの 7〜8 割が 4 kHz より上にあった (C6 前後の lead2 では基音より 4.5 倍の側帯波の方が大きい)。他の主役の音色
(−7〜−12 dB) より 6〜10 dB 明るく、3.2〜8 kHz に山がある。ハウスの lead2 は毎曲鳴り、>4 kHz の量で lead を上回る曲もあった
(11 曲中 4 曲で +1.1〜+10.6 dB)。これが「耳に痛い」主因と判断した。

触らなかったもの (前の値):

- techno の keys (techno_keys、ローパス 4.5 kHz): −15〜−20 dB。deephouse の lead・lead2 (deep_keys、ローパス 3.2 kHz): −12〜−29 dB
- eurobeat の arp (ks_pluck、ローパス 6 kHz): −4.8〜−5.8 dB だが伴奏で 15 dB 小さく、>4 kHz の量は lead の −14 dB。山なし
- trance の lead2 (trance_pluck): −4.1〜−8.5 dB だが saw のプラックで山なし (ベル系ではない)
- perc: ハウスの perc (カウベルを含む) は −11.6〜−39.4 dB。ユーロビートのタンバリン風のハット (hat、tone 0.95) は >4k が 0 dB・山 +17 dB だが
  ハットの音色 (ベル系ではない) で lead の −14〜−18 dB
- チップチューン (2A03 の制約の再現なので触らない): arp (chip_pulse12) −4.9〜−7.2 dB、lead −7.6〜−8.9 dB、山なし。痛い音は見当たらない
- 効果音のウインドチャイム (別の担当が調整中)

### 直した内容

- **fm_bell** (`crates/core/src/synth.rs`): 変調 (env2) の減衰を 1.5 → 0.5 秒 (高い倍音ほど早く消える本物の鐘に近い)、keytrack → fm −1.0
  (C4 から 1 オクターブごとに変調指数を 1 下げる。高い音ほどローパスを強めるのと同じ向き)、ローパス 2.5 kHz (reso 0.1) を足し、
  フィルタエンベロープで頭の約 50 ms だけ 1 オクターブ (5 kHz) 開いてアタックのきらめきを残す
- **トランスのベルのアルペジオ** (`crates/compose-std/src/compose/sound.rs`): シンセのローパス 4 kHz の上書きをやめ (プリセットのまま)、チェーンの EQ に
  ローパス 3 kHz を足す。アルペジオのカットオフはセクションのオートメーション (〜7 kHz) が開けるため。他のアルペジオの EQ は不変
- **euro_piano**: keytrack → fm −0.5 とローパス 6 kHz (reso 0.1)
- **glass_pad**: keytrack → fm −0.25 だけ (高い pad2 で効く)。フィルタは足さない (EDM で主役の pad になったときにカットオフの
  オートメーションが効き始めて音が変わるため)

音量は変えていない (下げた分の多くは 4 kHz より上で、lead_stands_out などの主役の基準はそのまま通る)。

### 前後 (曲の中、トラックの音量・チェーン込み)

| ジャンル | トラック | 音源 | >4k 前 → 後 | >8k 前 → 後 | 山 前 → 後 | 音量 (lead 比) 前 → 後 |
|---|---|---|---|---|---|---|
| house (11 曲) | lead2 | fm_bell | −0.8〜−0.9 → −8.3〜−9.7 | −1.2〜−2.5 → −17.4〜−18.1 | −1.5〜+8.0 → −2.3〜−1.1 | −11.3〜−15.2 → −13.1〜−16.8 |
| house 103 | lead | fm_bell | −1.1 → −9.2 | −3.2 → −17.7 | +7.3 → −1.1 | 主役 |
| edm 1・42 | keys | fm_bell | −1.5 → −10.6〜−10.8 | −4.0〜−4.3 → −19.8〜−20.0 | +3.5〜+3.7 → −1.3〜−1.4 | −1.7〜−2.7 → −2.6〜−4.3 |
| trance 2・20261210 | arp | fm_bell | −3.5 → −7.7 | −8.2〜−8.4 → −17.3〜−17.4 | +4.0〜+4.6 → −0.6〜−0.7 | −11.2〜−12.7 → −10.7〜−12.1 |
| eurobeat 2・3・20261210 | keys | euro_piano | −4.6〜−7.4 → −10.0〜−10.9 | −10.2〜−17.4 → −18.2〜−21.9 | +0.6〜+2.9 → −1.2〜+0.2 | +6.3〜+8.6 → +6.2〜+9.0 |
| trance 42 | pad2 | glass_pad | −5.3 → −8.7 | −10.4 → −15.9 | −1.0 → −1.9 | −4.5 → −4.5 |
| eurobeat 2・42 | pad2 | glass_pad | −6.9〜−8.6 → −10.3〜−11.8 | −13.8〜−16.7 → −18.8〜−21.3 | −0.7〜−0.5 → −1.9〜−1.5 | −5.6〜−5.9 → −5.4〜−5.7 |
| house 42 | pad2 | glass_pad | −9.3 → −12.4 | −17.8 → −22.4 | −0.6 → −1.5 | −10.3 → −10.1 |
| edm (5 曲) | vox・pad | glass_pad | −11.2〜−19.0 → −13.7〜−20.5 | −22〜−32 → −25〜−33 | 山なしのまま | ±0.2 |

ベル系は目安のリード (−7〜−12 dB / −14〜−24 dB、山なし) の範囲に入った。それ以外のトラックの値は前後で同じ。
曲全体 (ハウス・トランス・EDM・ユーロビート × 5 曲、`bell_loudness`): RMS −16.4〜−14.3 dBFS・peak −1.0 dBFS で、
前後の差は EDM 1 の −16.2 → −16.3 dB だけ (他は 0.0)。

聴き比べる場所: ハウス seed 1 の lead2 (drop 2 の小節 57〜72)、ハウス seed 103 のベルのリード (drop 1 の小節 33〜48)、
EDM seed 1 の keys (break 1 の小節 57〜64)、トランス seed 2 のベルのアルペジオ (verse 1〜drop 1 の小節 9〜56)、
ユーロビート seed 2 の keys (quiet sabi 1 の小節 105〜112)、トランス seed 42 の pad2 (break 1 の小節 57〜88)。

回帰テスト `bell_highs` (6 曲、上の聴き比べる場所のトラック): >4 kHz −7 dB 以下・>8 kHz −15 dB 以下・3.2〜8 kHz の山 0 dB 以下。

### 見送ったもの

- **3〜8 kHz を EQ で少し下げる**: ローパスと keytrack で山がほぼ消えた (euro_piano の 2 曲で +0.1〜+0.2 dB、他は 0 dB 以下) ので足さなかった
- **glass_pad のローパス**: 上の理由 (EDM の主役の pad のオートメーション)。keytrack だけで −7 dB の目安に入った
- **ハウスの lead2 の EQ (8 kHz の high −2 dB)**: プリセットで足りたので不変 (他のジャンルの lead2 と共通のチェーン)

## 高域の戻し (2026-12)

要望: 「全体的に高音域が必要以上に抑えられていてエッジの聞いた音がなくなっている状態なので、少しは聞こえる様にしたい。」
直前の「ベル系の高音」(上) の後、ウインドチャイム・オーケストラヒット・ダブステップでも高域を削る変更が続いた。痛さの原因
(フィルタ無しの FM ベルの 3〜8 kHz の山、高い音域での持続的な高域) は抑えたまま、輪郭と空気感を少し戻す。

### 計測 (`master_spectrum_report`)

マスター (曲全体の出力) を帯域ごとのエネルギーの全体比 (初版は <120 / 120–500 / 500–2k / 2–4k / 4–8k / 8–12k / >12k Hz、
帯域制限を入れてからは <20 / 20–120 / … / 12–22k / >22k の 9 帯。48 dB/oct のローパスの差) と、355 Hz〜11.4 kHz の 1 オクターブ帯の傾き (dB/oct。1 オクターブ帯で測るのでピンクノイズが 0、FFT の 1 Hz あたりの
傾きに直すと −3 dB/oct を足した値) で見る。表はジャンル × seed 1〜3 の平均 (レポートは `SEEDS` の 5 曲を出す)。過去の版は同じ計測を scratchpad にビルドした各版で取った
(作曲も版ごとに違うので、差には作曲の変化も入る)。

| ジャンル | dbf10b4 (高域を下げる前) | 8ec6947~1 (ベルの直前) | 8ec6947 (ベル) | 戻す前 (A の後) | 初版 (マスターのシェルフ +2 dB。取り消し) |
|---|---|---|---|---|---|
| house 4–8k / 8–12k / >12k / 傾き | −18.3 / −21.4 / −15.6 / −1.79 | 同じ | −18.3 / −21.7 / −15.8 / −1.80 | −17.6 / −21.6 / −15.8 / −1.67 | −17.2 / −20.3 / −14.0 / −1.49 |
| trance | −19.2 / −22.1 / −16.2 / −2.22 | −19.3 / −22.1 / −16.2 / −2.22 | −19.3 / −22.2 / −16.2 / −2.23 | −19.1 / −22.4 / −16.5 / −2.20 | −18.6 / −21.0 / −14.0 / −2.00 |
| EDM | −15.9 / −18.5 / −13.0 / −0.89 | −15.9 / −18.4 / −13.0 / −0.91 | −16.3 / −18.9 / −13.1 / −1.02 | −15.8 / −18.8 / −13.2 / −0.93 | −15.4 / −17.6 / −11.1 / −0.74 |
| eurobeat | −18.7 / −22.7 / −17.9 / −2.22 | −18.1 / −22.4 / −17.7 / −2.06 | −18.7 / −22.9 / −17.7 / −2.18 | −18.7 / −22.8 / −17.8 / −2.16 | −18.2 / −21.5 / −15.7 / −1.99 |
| chiptune | −14.9 / −17.9 / −17.9 / −2.29 | 同じ | 同じ | 同じ | 同じ (変えていない) |
| techno | (無し) | −20.1 / −22.6 / −17.4 / −2.62 | 同じ | −20.0 / −22.5 / −17.4 / −2.61 | −19.5 / −21.1 / −15.6 / −2.43 |
| deep house | (無し) | −22.3 / −22.2 / −16.3 / −2.87 | 同じ | −22.4 / −22.5 / −16.6 / −2.92 | −21.8 / −21.0 / −14.7 / −2.70 |
| dubstep | (無し) | (無し) | (無し) | −21.8 / −22.1 / −15.8 / −2.83 | −21.2 / −20.7 / −14.0 / −2.64 |

分かったこと: 高域を下げた変更 (ベル・チャイム・オーケストラヒット) は、それぞれのトラックでは大きく効いた (ベルの >4 kHz は −0.8〜−3.5 →
−8.3〜−10.8 dB) が、マスターの高域はどの版でも ±0.6 dB しか変わっていない (ベルの版で EDM の 4–8k が −0.4、ユーロビートが −0.6)。
「こもって聞こえる」のは直近の変更よりも、元々の全体の傾きによる: 1 オクターブ帯の傾きは EDM −0.9・house −1.7 のほかは
−2.1〜−2.9 dB/oct (FFT の傾きで −5.1〜−5.9 dB/oct)。一般的な EDM のマスターの目安 (FFT の傾きで −3〜−4.5 dB/oct = 1 オクターブ帯で
0〜−1.5 dB/oct) より 0.6〜1.4 dB/oct 暗い。ディープハウス・ダブステップは暗めが型なので、目安まで上げずに少しだけ戻した。

### 決まり: マスターの EQ はブーストしない

要望: 「マスターのイコライザはブースト入れない様にしたい。」 作曲が書くマスターのチェーンの eq は hp 25 Hz と 300 Hz −1 dB
(どちらもカット) だけ。明るさ・存在感はトラック側 (カットを緩める・音源のフィルタを開く) で出す。回帰テスト `master_eq_no_boost`
(マスターの eq の low / mid / mid2 / high が 0 dB 以下)。初版の「高域の戻し」で足した 5 kHz から上 +2 dB のシェルフと、以前からあった
3 kHz +1 dB (mid2) をどちらも外した。保存済みの譜面 (`examples/gen_*.yaml` など) のマスターの mid2 +1 dB は書き換えていない
(手書き・保存済みの譜面は譜面どおりに鳴らす)。その後 (2026-12-11) `examples/` の生成例と 2 曲組は今の作曲で作り直し、手書きの例
(`neon_highway`・`sunset_drive`・`genre_sounds`・`fx_showcase`) はマスターの eq のブーストを外した ([examples.md](examples.md))。
`tests/fixtures/*.yaml` はテストが PCM に依存するのでそのまま (`neon_highway.yaml` のマスターに `low: 1.0, high: 1.5` が残る)。

### 出力の帯域制限 (20 Hz〜20 kHz)

要望: 「余分な波形が出ない様に 20Hz 未満と 20kHz 以上はカットオフしたい。」 レンダラ (`Renderer` の最終段) と DJ の出力
(`Dj::process`) のリミッタの前に、常に `fx::BandLimit` (20 Hz のハイパスと 20 kHz のローパス。どちらも 2 次の Butterworth =
12 dB/oct、f64) を掛ける。譜面に書くものではないので、保存済みの譜面 (`examples/*.yaml`・`tests/fixtures/*.yaml`) にも効く。

- 置き場所: 曲の描画の最終段と DJ の出力段の両方。DJ のデッキは曲ごとに描画した PCM (帯域制限済み) を伸縮・スクラッチ・DJ の
  エフェクト (フィルタ・エコー・リバーブ) に通して混ぜるので、その後にもう一度掛けないと伸縮やスクラッチの遅い再生で 20 Hz 未満が
  出うる。2 回掛かると 40 Hz −0.53 dB・18 kHz −1.4 dB (DJ の出力だけ)
- リミッタの前: ハイパスの位相の回りでピークが上がるので、リミッタの前に置いて peak −1.0 dBFS を保つ
- それまでの処理: 作曲のマスターの eq の hp 25 Hz (12 dB/oct) とトラックごとの hp はあったが、出力段で必ず切る処理は無く、
  手書きの譜面や DJ の出力には何も無かった。20 kHz より上を切る処理はどこにも無かった (オシレータの折り返しなどで >22 kHz が
  全体の −20〜−26 dB あった)
- 周波数特性 (48 kHz、サイン波の定常状態): 10 Hz −12 dB、20 Hz −3 dB、40 Hz −0.26 dB、1 kHz 0 dB、16 kHz −0.2 dB、18 kHz −0.7 dB、
  20 kHz −3 dB、22 kHz −12 dB。ローパスは双一次変換なのでナイキスト (24 kHz) で 0 になる (テスト `band_limit_response`)
- 保存済みの譜面 (`examples/*.yaml` 11 曲・`tests/fixtures/*.yaml` 4 曲) の PCM はビット一致ではなくなる。前後の差: 20 Hz〜18 kHz の
  エネルギー −0.003〜−0.08 dB、RMS −0.01〜−0.13 dB、20 Hz 未満 −1〜−12 dB (マスターに hp の無い fixtures は −31〜−37 → −42〜−49 dB)、
  22 kHz より上 −3〜−9 dB (−19〜−31 → −28〜−37 dB)。peak はリミッタの掛かる曲は −1.00 dBFS のまま、掛からない曲は −0.2〜+0.6 dB
  (neon_highway の例 −2.13 → −1.52 dBFS。ハイパスの位相の回り)
- 次数: 4 次 (24 dB/oct) も試したが、ローパスの Q 1.3 の段の鳴きで DJ のスクラッチのクリック (`scrub_follows_pointer`) が
  元の曲より大きくなり、2 次に留めた。ハイパスの角を 15 Hz に下げても下の変化はほぼ同じだった
- 波形の変化: ハイパスの位相の回りで、キックの形 (160 → 50 Hz に下がるサイン) のピークが +0.77 dB (リミッタの前なので曲の peak は
  −1.0 dBFS のまま)。直流・サブソニックを含む音の計測が動いたので、テストの基準を 3 つ緩めた:
  `orch_hit_sound` の立ち上がり 3 → 10 ms (seed 1 が 1 → 9 ms。頭の直流の段差が消えてピークが下がり、発音の検出が手前の小さい音に
  掛かった。他の 4 曲は 1 ms のまま)、`peaktime_sound` のランブルの減衰 300 → 280 ms 以上 (290 ms。20 Hz 未満の尾)、
  `instrument_presets_sane` の比べる音との RMS の差 6 → 6.5 dB (string_pizz の KS の直流が消えて 6.1 dB)。
  `reverse_ends_on_bar` は終わりの判定を「切れ目の後の 10 ms が前の 10 ms より 15 dB 以上小さい」に (サンプル単位の一致から。ハイパスの尾で逆再生のキックは切れ目の後に −19 dB、クラッシュ −29 dB 残る)

### 直した内容 (作曲の上書き・チェーンだけ。プリセットは手書きの譜面が使うので変えない)

| 項目 | 前 → 後 |
|---|---|
| マスターの EQ (`master_fx`) | 3 kHz +1 dB (mid2) を外す。高域のシェルフは足さない (初版の 5 kHz +2 dB は取り消し) |
| 出力の帯域制限 | 無し → 20 Hz〜20 kHz (24 dB/oct、レンダラと DJ の出力のリミッタの前) |
| 伴奏の明瞭度のカット (`balance`) | 2.5 kHz −3 dB → −2 dB (`ACCOMP_CLARITY_CUT`。初版のまま)。−1 dB も試したが `lead_stands_out` (ハウス seed 2 のドロップ) が落ちた |
| トランス・ユーロビートの saw 系の主役のリード | シンセのカットオフ × 1.5 (+7 半音、`LEAD_OPEN`)。リードのホールの残響の highcut 8 → 10 kHz (`LEAD_HALL_HIGHCUT`、全ジャンル) |
| fm_bell を使う作曲のトラック (ハウスの lead・lead2、EDM の keys、トランスのアルペジオ) | シンセのローパス 2.5 kHz (プリセット) → 3.5 kHz (`BELL_LP`)。トランスのベルのアルペジオのチェーンの LP 3 → 4 kHz。変調の減衰・keytrack はそのまま (山を作らない) |
| ハット・オープンハット | 10 kHz の高域シェルフ −2 dB を外す (テクノのハットだけ残す)。テクノのオープンハットの LP 11 → 13 kHz。暗いハットの tone・LP は、ハットの重心の型 (`pianohouse_sound` 10.5 kHz 以下・`peaktime_sound` 9 kHz 以下) を超えたので変えない (tone 0.45 → 0.55 と LP +2 kHz を試してハウス 10.7 kHz・テクノ 9.8 kHz になった)。テクノの 3.5 kHz −3 dB (909 の共鳴) はそのまま |
| クラッシュ | 9 kHz の高域シェルフ −2 dB を外す |
| クラップ・スネアのルーム | 残響の highcut 8 → 12 kHz |
| ダブステップ | リードの 6 kHz シェルフ −4 dB を外す。3 拍目のスネア (clap) の 7 kHz −3 → −1.5 dB、パッド・コード・鍵盤・vox の 6 kHz −3 → −2 dB (高い重ねの pad2・lead2 の −4 dB はそのまま) |
| トランスのゲートの supersaw (`trance_gate`) | カットオフ 5 → 6 kHz |

トラック側の EQ のブーストは足していない (リードの `presence` の 3 kHz +2 dB は以前から)。

### 前後 (`master_spectrum_report`、ジャンル × `SEEDS` の 5 曲の平均。4–22k は 4〜22 kHz の合計)

| ジャンル | 前 (main の A まで): 4–8k / 8–12k / 12–22k / 4–22k / 傾き | 後 | >22k 前 → 後 | <20 前 → 後 |
|---|---|---|---|---|
| house | −17.6 / −21.4 / −16.5 / −13.2 / −1.76 | −17.9 / −21.4 / −16.5 / −13.3 / −1.86 | −22.3 → −30.6 | −58.6 → −60.8 |
| trance | −18.8 / −22.2 / −17.3 / −14.2 / −2.08 | −19.0 / −22.0 / −17.1 / −14.2 / −2.12 | −22.9 → −30.9 | −55.7 → −57.2 |
| EDM | −15.9 / −18.9 / −14.3 / −11.2 / −0.94 | −16.3 / −19.0 / −14.3 / −11.3 / −1.07 | −20.0 → −28.3 | −53.3 → −53.6 |
| eurobeat | −18.7 / −22.9 / −18.7 / −14.9 / −2.23 | −19.1 / −22.8 / −18.9 / −15.1 / −2.29 | −24.4 → −33.1 | −59.6 → −62.2 |
| chiptune | −15.0 / −17.9 / −18.6 / −12.1 / −2.29 | −14.9 / −17.8 / −18.7 / −12.1 / −2.28 | −25.9 → −35.8 | −63.1 → −66.9 |
| techno | −19.8 / −22.5 / −18.3 / −15.1 / −2.53 | −20.3 / −22.6 / −18.4 / −15.3 / −2.63 | −24.3 → −33.1 | −54.1 → −55.9 |
| deep house | −22.5 / −22.7 / −17.7 / −15.5 / −2.87 | −22.8 / −22.5 / −17.5 / −15.5 / −2.88 | −23.7 → −31.9 | −51.8 → −54.4 |
| dubstep | −21.5 / −21.9 / −16.5 / −14.5 / −2.74 | −21.9 / −21.7 / −16.6 / −14.5 / −2.80 | −22.2 → −30.7 | −54.0 → −56.4 |

マスターの高域の合計は、シェルフ無しでは前と同じ (4–22k −0.2〜+0.0 dB、4–8k は 3 kHz +1 dB を外した分 −0.2〜−0.5 dB、傾き −0.0〜−0.13 dB/oct)。
初版 (シェルフ +2 dB) の「>4 kHz +1.2〜1.8 dB・傾き +0.2」には届いていない。理由はマスターの 4 kHz より上の大半がスネア
(全体の −13〜−19 dB) とハット・オープンハット・クラッシュで、トラック側のカットを緩めた主役・ハットの分はマスターの合計を
ほとんど動かさないため (`master_highs_by_track`)。トラック単位では戻っている (seed 1、全トラックの合計に対する >4k / >8k dB):

| トラック | 前 | 後 |
|---|---|---|
| トランスの lead | −23.7 / −30.5 | −22.6 / −28.3 |
| ユーロビートの lead | −22.8 / −28.3 | −22.2 / −27.1 |
| ハウスの hat / ohat | −27.3 / −21.1 | −26.4 / −19.4 |
| ディープハウスの hat / ohat | −25.8 / −23.5 | −24.9 / −21.9 |
| テクノの ohat | −29.2 | −26.9 |
| ダブステップの clap (3 拍目のスネア) / hat | −21.3 / −32.6 | −20.1 / −31.8 |
| トランスの hat / ohat / crash | −26.2 / −21.7 / −24.9 | −24.6 / −20.1 / −23.3 |

マスターの合計を初版と同じだけ上げるには、スネアとハットをさらに明るく・大きくする (シャリシャリする方向) 必要があり、
今回は見送った。

- ベル系 (`bell_highs` の 6 曲、トラック単体): >4 kHz −8.3〜−10.8 → −6.1〜−8.2 dB、>8 kHz −14.4〜−20.0 → −14.6〜−15.6 dB、
  3.2〜8 kHz の山は −1.6〜−0.1 dB (山なしのまま。マスターの EQ を外しても描画はトラック単体なので同じ)
- 曲の RMS (8 ジャンル × 5 曲の平均): −0.08〜+0.04 dB。peak は全曲 −1.0 dBFS のまま

回帰テスト: `bell_highs` の上限を >4 kHz −7 → −5.5 dB・>8 kHz −15 → −14 dB に (山の上限 0 dB はそのまま)。`master_highs`
(8 ジャンル × 3 曲のマスターで 4〜22 kHz が −15.9 dB 以上・22 kHz より上が −25 dB 以下)、`master_eq_no_boost`、
`band_limit_response` (fx.rs) を足した。

聴き比べる場所: トランス seed 1 のリード (ドロップ)、ユーロビート seed 1 のリード (サビ)、ハウス seed 1 のハット、
ディープハウス seed 1 のオープンハット、トランス seed 2 のベルのアルペジオ (小節 9〜56)。

### 見送ったもの

- **プリセット (fm_bell・euro_piano・glass_pad・orch_hit) の値**: 手書き・保存済みの譜面の音が変わるので、作曲の上書きで戻した
- **ウインドチャイム・オーケストラヒットのローパス**: 時々鳴る効果音で、入った前後の版でマスターの高域の差は 0.6 dB 以内
- **主役のリード・プラックのアタックのフィルタエンベロープ**: ユーロビートは `punch` で既に明るい。他はカットオフを開いた分で様子を見る
- **スネア・ハットをさらに明るくする**: マスターの合計を初版と同じだけ上げるにはこれが要るが、シャリシャリする方向なので見送った

## 曲ごとの音色の揺らぎ (2026-12)

要望: 同じジャンルの曲が、音色の選択 (プリセット・チェーンの並び) が同じだと同じ音に聞こえる。音源とエフェクトの値を曲ごとに
揺らす。実装は `crates/compose-std/src/compose/sound/vary.rs` (`vary::apply`)。作曲の `sound::instruments` の直後 (`stereo`・`balance`・`gaps` の前)
に 1 回呼ぶ。

- 乱数: トラックごとの専用の系列 `Rng::new(seed, "timbre:<鍵>")`。既存の乱数の並びは変わらない (ノート・構成・音色の選択は
  揺らぎ無しと同じ。80 曲で確認)。同じ seed なら同じ値。重ねの写し (rlead・rkeys・kick_sc) は元のトラックと同じ鍵なので同じ値
- 譜面: プリセット + 上書きの形のまま、揺らした値が書かれる (0.01 / 0.001 / 1 Hz / 0.1 dB に丸める)。保存済みの譜面の解釈は
  変わらない (描画は譜面どおり)
- `gaps` のオートメーション (ギャップの前のリバーブ・ディレイの値の保持) は揺らした値から作られるので、その値も曲ごとに変わる

### 役割ごとの範囲

`oct(a, b)` は 2 の a〜b 乗倍 (オクターブ)、`×(a, b)` は倍率、`±` は足す幅 (どれも一様乱数)。

| 役割 (トラック) | 音源 | チェーン |
|---|---|---|
| キック (kick・kick_sc) | 減衰 oct(−0.1, +0.1) だけ。音程・アタック・tone は変えない (サイドチェインの検出とミックスの土台) | 揺らさない |
| ドラム (clap・snare・perc) | 減衰 oct(−0.2, +0.2)、tone −0.04〜+0.06 (暗い方は狭い。打楽器がマスターの 4 kHz より上の大半) | 下のチェーンの表 |
| シンバル (hat・ohat・shaker・crash・ride) | 同上。ユーロビートは減衰を短くする方だけ (16 分 1 つで切るオープンハット) | 同上 |
| ベース (bass) | 減衰・リリース oct(±0.2)、カットオフ oct(−0.2, +0.15)、reso −0.05〜+0.03、フィルタのエンベロープ ×(0.8, 1.15)。ダブステップのウォブルは音源を揺らさない | 同上 (ハイパス・ローパスは変えない) |
| 主旋律 (lead・rlead・lead2・gtr_lead・vox) | 減衰・リリース oct(±0.2)、アタック (4 ms より長いものだけ) oct(±0.3)、カットオフ oct(−0.3, +0.25)、reso、フィルタのエンベロープ、デチューン ×(0.8, 1.2)、osc2 の音量 ×(0.8, 1.2)、ノイズ ×(0.7, 1.2)、FM の深さ ×(0.85, 1.1)、KS のダンピング −0.08〜+0.1。ユーロビートの主旋律はアタック・減衰・リリース・フィルタのエンベロープ (`punch`) を変えない | 同上 |
| 鍵盤・パッド・コード・アルペジオ | 主旋律と同じ。トランスのゲートの supersaw (chords) はエンベロープを変えない。ベル (fm_bell) はカットオフ・FM の深さを上げない (`bell_highs`) | 同上 |
| 揺らさない | サブ・三角波 (tri)・ランブル・変わり目の FX (riser・rev_crash・impact など)・ウインドチャイム | — |
| チップチューン | 減衰・リリースだけ (2A03 の制約: 波形・デューティ・ユニゾン無しは変えない) | ディレイの帰還・量だけ (時間の種類は変えない) |

| チェーン | 範囲 |
|---|---|
| reverb | size ±0.05 (0.3〜0.95。ハウスの pad・lead は 0.75 以下、トランスの lead は 0.78 以上の型に収める)、damp −0.08〜+0.1、mix ×(0.85, 1.15) |
| delay | 主旋律以外は 3 割で付点 8 分 ⇄ 8 分を入れ替え、feedback −0.08〜+0.05 (0.55 まで)、mix ×(0.8, 1.15) |
| chorus・flanger・phaser | depth ×(0.75〜0.8, 1.2〜1.3)、mix ×(0.8, 1.2)、テンポ同期の周期は 1/3 で倍、phaser の中心 oct(±0.3) |
| drive | amount ×(0.85, 1.15)、mix ±0.1 |
| eq | 高域のシェルフ (カットがあるときだけ) −1〜+0.75 dB を足すが 0 dB を超えない (EQ はカットだけ。「高域の戻し」の決まり。シェルフの無いトラックに足すと暗い方にしか動かないので足さない)、ローパス oct(−0.2, +0.1) (打楽器は oct(−0.1, +0.1))、ハイパス oct(±0.15) (ベースはどちらも変えない) |
| width | 狭める方だけ ×(0.92, 1) (モノラル互換) |
| 揺らさない | サイドチェイン (comp)・duck・パン・tremolo・crush・filter (DJ のスイープ)・リバーブの predelay / lowcut / highcut |

編曲がセクションごとにカットオフを固定した所 (`Builder::hold`) では音源の値が鳴らないので、パッド・コード・アルペジオ・鍵盤は固定の値にも
同じ比を掛ける (検査 `held_cutoffs_vary`)。掃引 (イントロの開閉・ビルドの開きなど) と、ベース・主旋律 (303 のつまみ・リフの開閉・
ウォブル) は、ジャンルが値を決めた動きなので掛けない。

明るさは両方向に揺らす (上は下より狭い)。暗い方だけに寄ると「高域の戻し」と逆になるため。上向きはカットを浅くする・
カットオフを開く方で出す。

### 前後

- 揺らした値の数 (10 曲の中で違う値の組の数、`variety_report` と同じ数え方): ほとんどのトラックで音源・チェーンとも
  1〜3 通り → 9〜10 通り。例 (トランス): clap・hat・ohat・crash 1 → 10、pad 2 → 10、arp 2 → 10 / チェーン 7 → 10、lead 2 → 10
  (チェーンは前から 10)、lead2 1 → 10 / 4 → 10。揺らさない FX・サブ・ランブルは 1 のまま
- 例: トランス seed 1 と seed 2 の pad (warm_pad 系): 前はどちらも同じ値。後は seed ごとにカットオフ・リリース・リバーブの
  size / mix が違う (曲ごとの値は譜面の `inst` と `fx` にそのまま出る)
- 音量・帯域 (8 ジャンル × 10 曲): RMS −16.62〜−14.05 → −16.56〜−14.14 dB (1 曲の差は最大 0.26 dB、ハウス seed 1)、
  peak は全曲 −1.00 のまま。ジャンル平均の 4–22k は −0.0〜−0.3 dB、傾きは −0.01〜−0.04 dB/oct (暗い方へ少し。
  上向きを狭くした分)
- ノート: 8 ジャンル × 10 曲で、音源とチェーンの値とそれに付くオートメーションの値以外は揺らぎ無しの版と同じ (クリップ・配置・
  構成・コード)。保存済みの譜面 (examples・fixtures) は作曲を通らないので PCM は変わらない

## ユーロビートのサビの主旋律 (2026-12)

要望: 「euro-beat の主旋律がアタック弱くてかつリフとほぼ同じで聞き取りづらい。リフよりもより厚い音にしたい」。
リフ (synth riff) とサビの主旋律は同じ `lead` トラック・同じ音色で、鳴る区間が別だった (同時には鳴らない)。サビがリフの
続きに聞こえていた。

### 直した内容 (`euro_split_riff`、crates/compose-std/src/compose/sound.rs)

- リフの区間 (synth riff・アウトロ) の配置 (ノート・オートメーション) を `riff` トラックに移す。音源・音量・チェーンは
  今の lead のまま (厚いリード 6/10・歪んだ supersaw・明るい saw・矩形波重ね)。揺らぎ (vary) は lead と同じ系列なので値も同じ
- サビの `lead` は層にした音色に替える (乱数は使わない)
  - 層 1 (`lead`、中央の芯): euro_thick_lead を土台に、ユニゾンを 5 声・広がり 0.4 に寄せる。1 オクターブ上の矩形波 (0.3)
    と 1 オクターブ下の saw はそのまま。頭は 1 ms、フィルタのエンベロープ +3 oct・40 ms、ピッチの落ち (1 オクターブ・
    30 ms)、ノイズのクリック 0.3 (20 ms)。持続 0.35 (リフの `punch` と同じ) で頭を立てる
  - 層 2 (`lead_wide`、左右に広げたスーパーソー): saw × 9・デチューン 0.35・広がり 1.0、A 2 ms・D 100 ms・S 0.5。
    芯より 4.4 dB 小さく (音量 ×0.6)、チェーンは lead と同じでリバーブだけ外す (残響は lead のホール)
  - オクターブ上の層は芯の矩形波と、今までどおりサビ後半の `lead2`
- 見送ったもの
  - リフの定位を片側に寄せる・リフに帯域を譲らせる: リフとサビの主旋律は同時に鳴らないので効かない
  - サビの arp・ブラスの EQ のカット: サビの主旋律と曲の差 (K 特性) が +0.7〜+1.3 dB 上がり、`lead_stands_out` も通るので入れていない
  - 音域: サビの主旋律はリフより平均で 1〜3.5 半音低い (譜面の度数からの概算)。同時に鳴らないので変えていない

### 前後 (`euro_sabi_report`、`SEEDS` の 5 曲)

ソロは `LEAD_PHRASE` をチェーン込みで描画 (サビは lead + lead_wide)。アタックは 16 分のリフ (キックあり、芯の lead だけ)。
前はサビもリフと同じ音色なので、前のサビのソロの値はリフの列と同じ。

| seed | リフの音源 | 倍音の密度 Hz (リフ → サビ) | 頭 − 胴 dB (リフ / サビ) | 立ち上がり ms (リフ / サビ) | サビの主旋律 − 曲 (K) 前 → 後 | 曲の RMS / peak |
|---|---|---|---|---|---|---|
| 1 | euro_thick_lead | 2402 → 2631 | 4.9 / 4.6 | 0.9 / 0.9 | −8.9 → −8.0 | −15.30 / −1.00 |
| 2 | euro_hyper_saw | 1916 → 3996 | 4.0 / 3.7 | 0.7 / 0.7 | −6.2 → −5.5 | −15.34 / −1.00 |
| 3 | euro_thick_lead | 2666 → 3264 | 4.7 / 4.8 | 1.0 / 0.8 | −9.0 → −8.2 | −15.39 / −1.00 |
| 42 | euro_thick_lead | 3006 → 3791 | 4.1 / 4.7 | 0.9 / 0.9 | −8.7 → −7.9 | −15.93 / −1.00 |
| 20261210 | euro_hyper_saw | 2080 → 2408 | 4.0 / 4.2 | 1.0 / 0.8 | −8.2 → −7.2 | −15.15 / −1.00 |

- サビの >5 kHz の割合は前と ±0.5 dB (刺さる帯域の山は作っていない)。Side − Mid はサビ −7.5〜−9.2 dB (前 −6.3〜−8.6)。
  層 2 は広いが芯が中央なので、左右の相関は 0.71〜0.79 (`stereo_width_and_mono` も通る)
- アタック (頭 − 胴・立ち上がり) はリフと同じ程度。前のサビ (リフと同じ `punch` の音) より速くはなっていない。
  厚み (倍音の密度) と曲の中での大きさで差を付けた
- 回帰テスト `euro_sabi_vs_riff`: リフの区間のノートが riff にあり lead に無い、lead と riff の音源が違う、サビの層の倍音の
  密度がリフ以上、芯の頭 − 胴 3.5 dB 以上・立ち上がりがリフ + 0.3 ms 以内
  (2026-12-18 から頭 − 胴・立ち上がりは芯とアタックの層の合計で測り、芯の系統ごとの対象外を表で宣言する。
  docs/genres/eurobeat.md 6.6.1)

### 40 曲に広げたときの残り (リフの空間・揺らぎの幅)

`euro_sabi_vs_riff` を seed 1〜40 に広げると、リフの倍音の密度がサビを上回る曲 (seed 6・13・19・36。23 も近い) と、サビの芯の頭 − 胴が
3.5 dB を割る曲 (seed 22 で 3.4、seed 2 で 3.48) があった。曲ごとの値を変えて測った (リフの密度 Hz、seed 19 / 36):
残響を外す 1617 / 1518・ディレイを外す 2572 / 2906・デチューン 0.18 以上 1934 / 2912・歪みを外す 3012 / 3299 (そのまま 2883 / 3164)。
サビの芯の頭 − 胴 (seed 22): 歪みを外す 4.51・歪み 2.0 で 3.74・歪みの mix 0.4 で 3.54・残響を外す 3.67・コーラスを外す 3.43 (そのまま 3.39)。

- リフ (`euro_split_riff`): ディレイの付点 4 分 (主旋律の曲ごとの選択) は付点 8 分に縮め、リバーブの送りは × 0.7。16 分の刻みに
  長いエコー・残響が重なると隣の音の高さが混ざって倍音の密度が上がる
- リフのデチューンの揺らぎを × 0.8〜1.2 から × 0.9〜1.1 に狭める (`vary`。広げ方が小さいと密度が上がる)
- サビの芯 (`lead`) の歪みは強める側に揺らさない (量 × 0.85〜1.0、mix −0.1〜0。`vary`。乱数を引く回数は同じ)
- 結果 (seed 1〜40): 全曲で通る。サビ / リフの密度の比は最小 1.21 (seed 23: 2068 / 1611)、seed 19 は 2607 / 1670、seed 36 は
  3100 / 2420。サビの芯の頭 − 胴は最小 3.6 dB (seed 22)。回帰テストの対象を 40 曲にした (曲ごとに並列)

## 主旋律の一時的な音色替え (2026-12)

要望: 「主旋律の音源がずっと一緒だと耳が疲れてしまうので、サビ以外のところで一時的に変えておく展開も用意すると良いかも」。

### 作り (`lead_alt`、crates/compose-std/src/compose/sound.rs)

- 対象: lead がサビ / ドロップ以外 (イントロ・ヴァース・ビルド・ブレイク、`SectionKind` で判定) でも弾くジャンル
  (ハウス・ディープハウス・チップチューン)。曲ごとに 5 割 (`LEAD_ALT_P`、専用の乱数 `lead_alt`) で、それらのセクションの
  lead の配置を `lead_alt` トラックに移す。サビ / ドロップとアウトロは lead (曲の顔の音色) のまま
- ほかのジャンルは lead がドロップ / サビでしか鳴らない。サビ以外の主旋律は鍵盤 (keys)・vox・リフ (`riff`) で、もう
  別の音色なので入れない (テクノも同じ)
- 切り替えはセクションの頭 (配置ごと移す。4 小節の格子・セクション頭の決まりはそのまま)。チェーンは lead と同じ。
  チェーンのオートメーション (`fx.*`) は一緒に移し、音源のプロパティ (チップの duty・PWM の深さ) のオートメーションは
  lead に残す (音源が違うと当てられない)
- 音色 (既存のプリセットだけ。lead と同じプリセットは除く)
  - ハウス: Rhodes (エレピ)・house_organ・fm_bell (ローパス `BELL_LP`)
  - ディープハウス: Rhodes・Wurli・ビブラフォン風 (fm_bell の FM を半分・減衰 1.8 秒)
  - チップチューン: chip_pulse12 (デューティ 12.5%)・chip_duty_cycle (ノートごとのデューティ)。三角波はベースのチャンネルなので使わない
- 音量: 音量 1・lead のチェーンで `LEAD_PHRASE` を弾いた RMS の表 (`lead_unit_db`、`lead_alt_report`) から、lead と揃う倍率を掛ける

### 前後 (`lead_timbre_report`、ジャンル × 20 曲)

主旋律 = セクションごとに `MAIN_ORDER` の順で半分以上の小節にノートがあるトラック、音色 = (トラック, 音源)。
前 = lead_alt を lead (元の音色) として数えた値。

| ジャンル | 1 曲の主旋律の音色の数 前 → 後 | 同じ音色が続く最長 (秒、平均 / 最大) 前 → 後 | lead_alt の曲 |
|---|---|---|---|
| ハウス | 3.8 → 4.3 | 117 / 172 → 75 / 168 | 11 / 20 |
| ディープハウス | 3.8 → 4.3 | 120 / 189 → 79 / 189 | 11 / 20 |
| チップチューン | 2.0 → 2.5 | 151 / 215 → 107 / 215 | 11 / 20 |
| ほか 5 ジャンル | 変わらない | 変わらない | 0 / 20 |

- 音量: lead_alt − lead (`LEAD_PHRASE` のソロ、替えた音色ごとの平均) −1.8〜+2.2 dB (ハウスの organ ⇄ bell が大きい。
  揺らぎが lead と lead_alt で別に掛かる分)、ほかは ±0.6 dB
- 最大が変わらないのは lead_alt の入らない曲 (5 割)
- 回帰テスト `lead_alt_switch`: 3 ジャンル × 20 曲で 5〜15 曲に入る・音源が lead と違う・ドロップ / サビ・アウトロで
  始まる配置が無い・ソロの RMS が lead と ±2.5 dB 以内、ほかのジャンルには入らない

## 強弱とフィルタの動き (2026-12)

要望: 「ノートベロシティやオートメーション的なフィルタを加えて少し古臭さを抜きたい」。音符の強さが一定に近く、フィルタも
(ビルドの開閉・ダブステップのウォブル・プリセットの LFO 以外は) 止まったままのパートが多く、打ち込みが平板に聞こえていた。

### 現状 (`expression_report`、9 ジャンル × seed 1〜3)

- ベロシティが 1 種類 (全部 100) のパート: アルペジオ・コード・ピチカート・オーケストラヒット・パーカッション・クラップ・
  オープンハット (全ジャンル)、lead2 (ほぼ)。ハットは 16 分の型 (100 / 80 / 55) を持つが毎小節まったく同じ値。
  ベースは rhythm.rs のパターンが書いた 2〜4 種類 (8 分の裏 80 など)
- 音源の velocity は音量 (振幅に比例) と、mods の `velocity → cutoff / fm` を持つ音源 (acid・house_stab・
  house_fm_bass・ピアノ系など) の音色に効く。どの音源にも mods で足せる (エンジンに新しい機能は要らない)
- フィルタが時間で動くシンセのトラック: 222 本中 66 本、動く小節の割合 20%。パッド (プリセットの LFO) と、
  イントロ・ビルドのカットオフのスイープ (アルペジオ・コード・ベース) がほとんど。ドロップ・ヴァースのコード・ベース・
  アルペジオは hold (段の切り替え) だけで止まっている

### 入れたもの (`crates/compose-std/src/compose/sound/expression.rs`、作曲の最後 `form::gaps` の後)

役割は `vary::role` (トラック名) で決めるので、ジャンルを足しても同じ名前のトラックに効く。乱数は専用の系列 `expression`。

- ベロシティ (clip ごと。位置は小節の中の拍)
  - 拍の中の位置の重み (小節頭 / 拍頭 / 8 分の裏 / 16 分): ハット 1 / 0.95 / 0.8 / 0.68、パーカッション 1 / 0.95 / 0.85 / 0.75、
    ベース 1 / 0.96 / 0.88 / 0.8 (オクターブ上 = 最低音から 7 段以上は ×0.9)、コード・鍵盤 1 / 0.95 / 0.88 / 0.84、
    アルペジオ 1 / 0.93 / 0.86 / 0.8 (高い音を少し強く、±4%/σ)
  - 主旋律 (lead・lead2・vox ほか): 高い音・長い音を少し強く (各 ±5%/σ、±1.5σ で切る)、小節頭 +3%
  - 揺らぎ: 音ごとに ±3% (ハット・パーカッションは ±4%)
  - 既にベロシティを書いた clip (ハットの型・アシッドのアクセント・ゴーストノート) は型を保ち、揺らぎだけ
  - 強弱の形そのものが意味を持つ clip は揺らぎも掛けない (`keeps_shape`): ビルドのロール (`melroll*`)・ハモリ (`harm*`)・
    連打 (`*_rep`)・主旋律の下支え (`under*`)・フィル (`fill*`・`roll*`・`gap_fill*`)・変わり目の FX (`fx_*`) と、書いた
    ベロシティが単調に増える / 減る clip (クレッシェンド)。旋律 > 連打 > ハモリ > 下支えの強さの順も崩さない。
    キック (`kick_fade_in` を含む)・リバースシンバル・チャイムなどの FX のトラックは元から対象外
  - clip ごとに 2 乗平均を元に戻す (トラックの音量・ミックスのバランス・サイドチェインは変わらない)
  - 複数のトラックで使う clip (ゴーストキック・重ねの写し) は、使うトラックの付け方が揃うときだけ
  - ただし lead の clip は、付け方の違うトラック (主旋律の層の `lead_wide`・`lead_air`、big room のドロップの重ね `stab_*`、
    future house の旋律をなぞるベースなど) が写して鳴らしても lead の付け方で付ける (写した側も同じ強弱で鳴る)。乱数は専用の
    系列 `expression-lead` (ほかのトラックの揺らぎは変わらない)。テスト `lead_layers_keep_dynamics` が全ジャンルで見る
- ベロシティ → カットオフ: フィルタのある音源 (ベース 0.4 oct、コード・鍵盤・アルペジオ・主旋律 0.6 oct) に足し、
  ベロシティ 100 で元のカットオフになるよう静的なカットオフを下げて補う。カットオフのオートメーションがあるトラックは
  補えない (オートメーションの値がずれる) ので足さない。既に持つ音源もそのまま
- フィルタの LFO (`filter.lfo_depth` をセクションの頭で切り替える。周期は拍に同期): パッド・コード 32 拍 0.35 oct、
  アルペジオ 16 拍 0.4 oct、ベース 32 拍 0.2 oct。周期はセクションの区切り (4 小節の格子) の倍数で曲頭に位相を揃えるので、
  切り替えの時点の LFO は 0 (段差が出ない)。ビルドと、カットオフのスイープが始まるセクションは 0 (既存のスイープを揺らさない)。
  プリセットが LFO を持つ音源 (パッドの多く) は触らない。正弦の LFO は対数で上下対称なので、高域の平均はほぼ変わらない
  (`master_highs` の余裕を食わない。EQ のブーストは使わない)
- 型として残すもの: キック (サイドチェインの検出元)・パッド (持続音)・サブ・ダブステップのベース (ウォブル)・
  トランスのコード (ゲート)・ユーロビートのリードとリフ (punch)

### ジャンルの加減 (判断)

- チップチューン: 当時の音源の制約が型なので、強弱を半分にし、2A03 の音量の 16 段に丸める。揺らぎ・ベロシティ → カットオフ・
  フィルタの LFO は無し (フィルタの無い音源)
- シンセウェーブ: レトロさ (当時のシーケンサの均一な打ち込み) が型なので「古臭さを抜く」対象から外す方に寄せ、
  強弱を半分にし、フィルタの LFO は足さない。ベロシティ → カットオフは足す (ポリシンセの鍵盤の弾き方の範囲)

### 前後 (`expression_report`、9 ジャンル × seed 1〜3。種類はベロシティの種類の 1 曲の平均、動くはフィルタが動く小節の割合)

| ジャンル | パート | 種類 前 → 後 | 幅 前 → 後 | 動く 前 → 後 |
|---|---|---|---|---|
| ハウス | bass | 3.3 → 18.0 | 55〜120 → 54〜120 | 10% → 82% |
| ハウス | chords | 1.0 → 4.7 | 100 → 92〜113 | 0% → 82% |
| ハウス | hat | 6.0 → 16.0 | 55〜100 → 53〜103 | — |
| ディープハウス | bass | 4.3 → 14.0 | 70〜100 → 69〜103 | 0% → 79% |
| ディープハウス | chords | 1.0 → 2.7 | 100 → 92〜111 | 0% → 79% |
| テクノ | arp | 1.0 → 11.0 | 100 → 92〜115 | 51% → 95% |
| テクノ | bass | 3.0 → 13.0 | 70〜120 → 69〜122 | 13% → 83% |
| EDM | arp | 1.0 → 11.7 | 100 → 90〜115 | 17% → 100% |
| EDM | chords | 1.0 → 11.3 | 100 → 91〜115 | 0% → 83% |
| EDM | lead | 3.0 → 26.7 | 52〜100 → 52〜118 | — |
| トランス | arp | 1.0 → 11.7 | 100 → 90〜115 | 21% → 100% |
| トランス | bass | 4.0 → 19.3 | 70〜100 → 68〜106 | 2% → 88% |
| トランス | chords (ゲート) | 1.0 → 1.0 | 変わらない | 0% → 0% |
| ダブステップ | chords | 1.0 → 2.0 | 100 → 93〜107 | 0% → 83% |
| ダブステップ | keys | 1.0 → 21.0 | 100 → 89〜110 | — |
| ユーロビート | arp | 1.0 → 12.3 | 100 → 91〜115 | 0% → 100% |
| ユーロビート | chords | 1.0 → 12.0 | 100 → 90〜110 | 0% → 100% |
| ユーロビート | lead・riff | 変わらない (punch) | | |
| シンセウェーブ | arp | 1.0 → 7.0 | 100 → 94〜105 | 34% → 34% |
| チップチューン | arp | 1.0 → 2.0 | 100 → 93〜102 (16 段) | — |

- フィルタが動くシンセのトラック 66 → 102 本 (222 本中)、動く小節の割合 20% → 42%
- マスター (`master_spectrum_report`、ジャンル × `SEEDS` 5 曲の平均): RMS の差 ±0.02 dB、4–22 kHz の差 ±0.1 dB
  (ディープハウス −14.9 → −14.9、チップチューン −11.8 → −11.7)。peak はどれも −1.0 dBFS のまま
- 回帰テスト (`crates/compose/src/compose/tests/expression.rs`): `velocity_has_dynamics` (ハットが 3 種類・幅 10 以上、
  ハット・ベース・コード・鍵盤・アルペジオ・主旋律のうち 3 本以上が同じく強弱を持つ、チップチューンのアルペジオは 16 段)、
  `filter_moves_in_songs` (チップチューン・シンセウェーブ以外でフィルタが動くシンセのトラックが 3 本以上、うち 2 本以上は
  曲の半分以上で動く)

### 見送ったもの

- フレーズ単位のクレッシェンド / デクレッシェンド (2〜4 小節かけて強く): clip は 1 小節のループが多く、clip の中で付けると
  毎小節同じ山になる。配置を割って clip を複製すれば出来るが、配置の数が増えるので見送った
- 揺らぎが clip のループごとに同じ (1 小節の clip は毎小節同じ揺らぎ = 録音したループ風)。上と同じ理由
- ゴーストノートの追加 (音符を足すことになるので対象外。既にある弱い 16 分を弱いまま残す)
- カットオフのオートメーションがあるトラックへのベロシティ → カットオフ (補正にオートメーションの値の書き換えが要る)

## プリセットの追加 (候補が 1〜2 個の役割、2026-12)

要望: 「選べる音色を増やすために、無理ない範囲でプリセットを増やしたい。特に選択肢が 1, 2 個しかないもので音作りに幅があり
今のパラメータでも十分作れるものを増やしたい」。合成エンジンには機能を足さず、既存のパラメータの組み合わせだけで作った。

### 現状 (選択のコードから。確率は 1 曲で選ばれる割合)

| ジャンル | 役割 | 候補 (確率) | 数 | 増やしたか |
|---|---|---|---|---|
| ハウス | lead | Epiano 1/2・Organ 1/4・Bell 1/4 | 3 | — |
| ハウス | bass | house_organ_bass 3/7・house_fm_bass 3/7・saw pluck 1/7 | 3 | — |
| ハウス | pad | warm_pad・pwm_pad (1/2) | 2 | 見送り (既に 2、高域の pad2 が 4 種) |
| トランス | lead・bass・chords・arp・pad | 2 ずつ (supersaw 2/3 など) | 2 | 見送り (ゲート・ローリングなど型の音色で、2 つで足りる) |
| EDM | arp | edm pluck のみ | 1 | 見送り (ドロップの主役はリードとコード。アルペジオは控えめのパート) |
| EDM | lead・chords・pad | 2〜3 | 2〜3 | — |
| ユーロビート | chords | euro_brass のみ | 1 | 見送り (ブラスのスタブがジャンルの型) |
| ユーロビート | lead | thick 6/10・hyper 2/10・euro 1/10・saw+square 1/10 | 4 | — |
| チップチューン | tri | chip_tri のみ | 1 | 見送り (2A03 の三角波チャンネルの制約) |
| チップチューン | lead・arp | 2 ずつ | 2 | — |
| テクノ | pad (ドローン) | techno_drone のみ | 1 | **+1** `techno_pulse_drone` |
| テクノ | arp | techno_pluck のみ | 1 | **+1** `techno_fm_pluck` |
| テクノ | chords | techno_stab のみ | 1 | 見送り (ダブテクノのスタブが型。カットオフは曲ごとに揺れる) |
| テクノ | lead | techno_lead・acid・stab の単音 (1/3 ずつ) | 3 | — |
| ディープハウス | pad | deep_pad のみ | 1 | **+1** `deep_string_pad` |
| ディープハウス | chords | deep_stab のみ | 1 | 見送り (オルガン寄りのスタブが型。lead がオルガン版を 3 割で使う) |
| ディープハウス | bass | deep_sub_bass・deep_roll_bass (キットで決まる) | 2 | — |
| ダブステップ | keys・chords | dub_keys のみ | 1 | **+1** `dub_bell_keys` (2 トラックで同じ選択) |
| ダブステップ | pad・lead | dub_pad・dub_lead のみ | 1 | 見送り (リードはメロディック・ダブステップの声の音色、パッドは LFO の型。次の候補) |
| ダブステップ | bass | wobble 7/10・reese 3/10 | 2 | — |
| シンセウェーブ | bass | synth_bass のみ | 1 | **+1** `synth_saw_bass` |
| シンセウェーブ | pad | synth_pad のみ | 1 | **+1** `synth_poly_pad` |
| シンセウェーブ | lead | synth_lead のみ | 1 | **+1** `synth_square_lead` |
| シンセウェーブ | chords・arp・keys | synth_brass・synth_arp・synth_keys のみ | 1 | 見送り (ブラスのスタブ・パルスのアルペジオ・DX のエレピが型) |

### 作り (`crates/core/src/synth.rs` の `Preset::base`、ジャンル特化の表は [score_format.md](score_format.md))

- 選択: 各ジャンルのファイル (`sound/synthwave.rs`・`deephouse.rs`・`peaktime.rs`・`melodicdubstep.rs`) で、既存の候補と半々。乱数は
  ジャンルごとの専用の系列 (`preset:<ジャンル>`) で、既存の乱数の並び (曲ごとのカットオフ・ディレイなど) は変わらない。
  譜面のうち変わるのは選ばれたトラックの音源・音量と、それに追従する音量のオートメーション (`balance` の hold) と、
  強弱とフィルタの動き (前節) のフィルタの LFO の配置だけ。ノート・配置・曲名は 5 ジャンル × 10 曲で全く同じ
- 音量: 同じフレーズのソロ (`new_sounds_sane` と同じ) の RMS をもう一方の候補に揃える倍率をトラックの音量に掛ける
  (`*_GAIN`。回帰テスト `new_presets_level_matched` で ±1.5 dB)
- 曲ごとの揺らぎ (`vary.rs`) はトラック名の役割で掛かるので、追加の音色にもそのまま掛かる。強弱とフィルタの動きも同じ
  (`deep_string_pad` はプリセットに LFO が無いので、セクションごとのフィルタの LFO が掛かる)

### 既存の候補との違い (`new_preset_report`、`new_sounds_sane` と同じフレーズのソロ。値は 追加 / 既存)

重心は `MASTER_BANDS` の帯のエネルギーで重み付けした中心の目安 (基音の多い低い帯に引っ張られる)、アタックは最初の音が
最大の −3 dB に届くまで、減衰は全音符の和音が最大から −20 dB に落ちるまで (小節の中で落ちなければ小節の長さ 1645 ms)、
広がりは 1 − L/R の相関。RMS の差は倍率を掛ける前 (倍率を掛けた後は ±0.1 dB)。

| 追加 | 既存 | RMS の差 → 倍率 | 重心 Hz | アタック ms | 減衰 ms | 広がり |
|---|---|---|---|---|---|---|
| `synth_saw_bass` | `synth_bass` | −5.7 dB → ×1.93 | 110 / 113 | 0 / 15 | 175 / 1645 | 0.02 / 0.00 |
| `synth_poly_pad` | `synth_pad` | +0.2 dB → ×0.98 | 459 / 508 | 110 / 135 | 655 / 1025 | 0.31 / 0.17 |
| `synth_square_lead` | `synth_lead` | +2.4 dB → ×0.76 | 490 / 586 | 5 / 55 | 1645 / 1410 | 0.00 / 0.00 |
| `deep_string_pad` | `deep_pad` | +2.0 dB → ×0.79 | 445 / 397 | 135 / 120 | 1055 / 670 | 0.40 / 0.27 |
| `techno_pulse_drone` | `techno_drone` | +3.3 dB → ×0.68 | 484 / 460 | 140 / 140 | 435 / 415 | 0.45 / 0.32 |
| `techno_fm_pluck` | `techno_pluck` | +2.8 dB → ×0.72 | 437 / 635 | 0 / 0 | 105 / 105 | 0.00 / 0.00 |
| `dub_bell_keys` | `dub_keys` | −0.5 dB → ×1.06 | 418 / 387 | 0 / 5 | 490 / 635 | 0.00 / 0.00 |

- `synth_saw_bass` は 8 分で跳ねるプラック (減衰が短い)、`synth_bass` は持続するシーケンスベース
- `synth_poly_pad` はフィルタが 1.2 秒かけて開く (暗く始まって膨らむ)、`synth_pad` は Juno 風に最初から明るい
- `synth_square_lead` はアタックが速く (5 ms) 中域の細い矩形波、`synth_lead` は saw のうなり
- `techno_fm_pluck` は同じ長さで重心が低い金属的な粒 (FM の側帯波)、`techno_pluck` は saw のフィルタのプラック
- 広がりの 0 は単体の描画 (チェーン無し) の値。曲ではチェーンのコーラス・幅が掛かる

### 前後

- 10 曲 (seed 1〜10、`variety_report`) で各役割に出てくる音色の種類: シンセウェーブ bass・pad・lead 1 → 2、
  ディープハウス pad 1 → 2、テクノ pad・arp 1 → 2、ダブステップ chords 1 → 2・keys 1 → 2 (keys は 7 曲に出る)。ほかは変わらない
- マスター (`master_spectrum_report`、`SEEDS` 5 曲の平均、強弱とフィルタの動きの後 → 追加の後):
  シンセウェーブ RMS −16.14 → −15.91 dBFS・4–22k −11.4 → −11.8 dB、ディープハウス −15.27 → −15.35・−14.9 → −14.9、
  テクノ −15.83 → −15.83・−15.2 → −15.3、ダブステップ −15.05 → −15.06・−14.0 → −13.9。peak はどれも −1.0 dBFS。
  曲ごとの RMS は −16.5〜−14.5 dBFS (各ジャンルの `*_loudness` の −17〜−14 の範囲)
- `lead_stands_out`・`master_highs`・`stereo_width_and_mono` (モノラル互換)・各ジャンルの `*_sound` / `*_shape` / `*_loudness` は
  テストを変えずに通る。`synthwave_sound` のリードの検査 (モノのグライド) は `synth_square_lead` も認めるように直した
- 保存済みの譜面 (`examples/*.yaml`・`tests/fixtures/*.yaml`) は既存のプリセットの値を変えていないので PCM は変わらない

### 見送ったもの

- 上の表の「見送り」。次に増やすならダブステップのパッド (LFO の無いガラス系) と EDM のアルペジオ (FM のプラック)

## 主旋律の層 (2026-12)

要望: 「今の音源数だと似たパターンが多くて曲のバリエーションが広くないから、組み合わせ爆発を意図的に起こしてマンネリ感を消したい」。
計測 (docs/variety.md) で、主旋律の音色は全ジャンルで 1〜3 種類、続けて聴くと直近 5 曲に同じ主旋律の音色がある割合が 81〜100% だった。

### 現状 (変更前。ドロップ / サビの主旋律 = `lead`)

| ジャンル | 芯 (確率) | 重ね・チェーン |
|---|---|---|
| ハウス | house_piano 1/2・house_organ 1/4・fm_bell 1/4 (`sound::choose`) | lead2 (fm_bell、1 オクターブ上、最後のドロップ)。EQ → トレモロ / コーラス → サイドチェイン → ディレイ → ホール。サビ以外は 5 割で lead_alt |
| トランス | supersaw 2/3・trance_lead 1/3 | lead2 (trance_pluck)。presence → 揺れ物 → サイドチェイン → ディレイ → ホール |
| EDM | bigroom_lead 3/4・FM ブラス 1/4 | lead2 (パルス)。drive → presence → サイドチェイン → ディレイ → ホール |
| ユーロビート | サビ: 厚いリード (euro_thick_lead を狭く) + `lead_wide` (スーパーソー、-4.4 dB) の 1 通り。リフ (`riff`) は thick 6/10・hyper 2/10・euro 1/10・saw+square 1/10 | drive → presence → 揺れ物 → サイドチェイン → ディレイ → ホール (層は残響なし) |
| チップチューン | chip_lead・chip_pwm_lead 1/2 ずつ | pulse2 (エコー / 3 度下)。crush → エコー |
| テクノ | techno_lead・techno_acid・techno_stab 1/3 ずつ | lead2 (techno_pluck) |
| ディープハウス | deep_keys 0.7・deep_stab 0.3 | lead2 (deep_keys) |
| ダブステップ | dub_lead のみ | lead2 (dub_keys) |
| シンセウェーブ | synth_lead・synth_square_lead 1/2 ずつ | lead2 (synth_keys) |

### 作り (`crates/compose-std/src/compose/sound/lead_layers.rs`、`sound::instruments` の最後)

- 主旋律の音色 = **芯 × 重ねる層 × アタックの層**。それぞれ専用の乱数の系列 (`lead-core`・`lead-body`・`lead-attack`) で独立に選ぶ。
  既存の乱数の並び・音符・構成・他のパートの音色は変わらない
- 層は lead のドロップ / サビ (`Part::Drop`) のノートを写した別トラック (`lead_oct`・`lead_dbl`・`lead_wide`・`lead_pluck`・`lead_click`)。
  音符は同じ (下支えは写さない。セットアップに掛かるアウフタクトは lead と同じく写す: 抜けるとドロップの頭の 1 小節が欠けて 4 小節の格子から外れる)、チェーンは lead と同じで残響だけ外す (芯のホールに任せる)
- 音量: 層ごとに芯との差 `db` を決め、音源の大きさの違いは `gain` で補う (層の数だけの値。組み合わせの表は持たない)。
  重ねる層を足した分 (非相関の和 1 + Σ10^(db/10)) を、ドロップの間だけ芯と層をまとめて下げる (`hold` で lead の volume、
  基準の組 (今までの音) の合計に揃える)。アタックの層は短く曲の RMS にほぼ足されないので数えない
- 相性の悪い組は `Table::bad` で引き直す (アタック → 重ねる層の順に、それぞれの系列から)
- 層のトラックは揺らぎ (`vary`) で lead と同じ役割 (Lead) に入れる。ユーロビートの `lead_wide` と空気の層 `lead_air` は揺らさない
  (Fixed)。強弱 (`expression`) は役割に依らず、層が鳴らす lead の clip に lead の付け方で付ける (上の「強弱」の項)
- EQ のブーストは使わない (層の明るさは音源の値で)

| ジャンル | 芯 | 重ねる層 | アタックの層 | 除いた組 | 組の数 |
|---|---|---|---|---|---|
| ハウス | 既存 3 種 | なし / `lead_oct` (house_organ、1 オクターブ上、-9 dB) / `lead_dbl` (Rhodes、同じ高さ、-6 dB) | なし / `lead_pluck` (ks_pluck、1 オクターブ上、頭 -8 dB) / `lead_click` (FM の短い打撃、頭 -9 dB) | fm_bell + click (ベルの FM の頭に重なり 2〜8 kHz が刺さる) | 24 |
| ユーロビート (サビ) | 今までの芯 + 「広い」(saw × 9・デチューン 0.22・広がり 0.7) | `lead_wide` / `lead_wide` + `lead_oct` (euro_lead、1 オクターブ上、-8 dB) | なし / `lead_pluck` (pluck、1 オクターブ上、頭 -9 dB) / `lead_click` (頭 -10 dB) | — | 12 |
| トランス | 既存 2 種 (supersaw・trance_lead) | なし / `lead_oct` (supersaw × 7、1 オクターブ上、-10 dB) / `lead_dbl` (supersaw × 9 を左右いっぱい・デチューン 0.45、-6 dB) | なし / `lead_pluck` (trance_pluck、1 オクターブ上、頭 -9 dB) / `lead_click` (頭 -10 dB) | — | 18 |
| EDM | 既存 2 種 (bigroom_lead・FM ブラス) | なし / `lead_oct` (supersaw × 5、1 オクターブ上、-10 dB) / `lead_5th` (bigroom_lead を 5 度上 (`arp: [7]`)、-9 dB) | なし / `lead_pluck` (pluck、1 オクターブ上、頭 -9 dB) / `lead_click` (頭 -10 dB) | — | 18 |
| テクノ | 既存 3 種 | なし / `lead_oct` (techno_lead、1 オクターブ上、-10 dB) / `lead_5th` (techno_stab を 5 度上、ダブテクノの 5 度、-9 dB) | なし / `lead_pluck` (techno_pluck、1 オクターブ上、頭 -9 dB) / `lead_click` (10 ms のノイズの粒、頭 -10 dB) | — | 27 |
| ディープハウス | 既存 2 種 (deep_keys・deep_stab) | なし / `lead_dbl` (Wurli をローパス 1.4 kHz、-11 dB) / `lead_oct` (ビブラフォン風 = fm_bell の FM を半分、1 オクターブ上、-15 dB) | なし / `lead_pluck` (ks_pluck を暗く、1 オクターブ上、頭 -15 dB) / `lead_click` (頭 -14 dB) | — (芯が暗いので層を小さく。2〜8 kHz の増えが +3 dB を超えた組をこの大きさで消した) | 18 |
| ダブステップ | dub_lead + 「中空」(1 オクターブ下を矩形波)・「広い」(saw × 5・広がり 0.8) | なし / `lead_oct` (dub_lead、1 オクターブ上、-10 dB) / `lead_dbl` (supersaw × 7、ローパス 2.4 kHz、-7 dB) | なし / `lead_pluck` (頭 -9 dB) / `lead_click` (頭 -10 dB) | — | 27 |
| シンセウェーブ | 既存 2 種 + 「オクターブの saw」(synth_lead の osc2 を 1 オクターブ上の saw に) | なし / `lead_oct` (synth_arp のパルス、1 オクターブ上、-10 dB) / `lead_dbl` (synth_brass、-7 dB) | なし / `lead_pluck` (頭 -9 dB) / `lead_click` (DX 風の FM、頭 -10 dB) | — | 27 |
| ニューディスコ | disco_vox + 「明るい」(うなりの矩形波を 1 オクターブ上の saw に)・「厚い」(saw × 3・広がり 0.6) | なし / `lead_dbl` (ストリングスマシンのユニゾン、-8 dB) / `lead_oct` (フィルタの saw × 2、1 オクターブ上、-11 dB。フレンチ・タッチ) | なし / `lead_pluck` (disco_clav、1 オクターブ上、頭 -9 dB。同じ高さは芯の矩形波と打ち消し合い合計が 1.6 dB 下がった) / `lead_click` (頭 -10 dB) | — | 27 |
| チップチューン | 層のトラックは足さない (2A03 のチャンネル数: パルス 2・三角波・ノイズは使い切っている)。芯の作りを選ぶ: デューティ (今まで / 12.5 % / 50 %。PWM のリードは変えない) × ビブラート (今まで / 速く浅く 7.5 Hz / 遅く深く 4.5 Hz) × 頭の装飾 (今まで / 1 オクターブ上から 30 ms / 5 度上から 40 ms で落とす、アルペジオ風) | | | — | chip_lead 36・PWM のリード 12 (今までのしゃくりの有無を含む) |

- 層の大きさ: 重ねる層は `LEAD_PHRASE` のソロの RMS の芯との差、アタックの層は 16 分の各音の頭 30 ms の RMS の差
- ユーロビートの芯の候補 (同じフレーズのソロ、`lead_layers_report`): 今までの芯 / 広い = 重心 1775 / 1559 Hz、広がり (1 − L/R 相関) 0.21 / 0.28、
  `lead_wide` と重ねた倍音の密度 2684 / 3059 Hz、ソロの RMS は gain 0.89 で ±0.1 dB
- ユーロビートで見送った芯: 上の層を 1 オクターブ上の saw にした「明るい」・25% パルスの「鼻声」・サブを矩形波の「中空」・
  euro_hyper_saw / euro_lead から作った芯。どれも `euro_sabi_vs_riff` (サビの層の倍音の密度 ≥ リフ) を下回る曲が出た
  (40 曲で 4〜9 曲。変更前の main も 40 曲では 8 曲が下回る指標で、回帰テストの `SEEDS` の 5 曲は全部通る組だけ残した)。
  ブラスの重ね (euro_brass、同じ高さ) もサビの密度を下げたので見送った

### 前後

`sameness_report` (100 曲、連続再生 20 曲 × 5 回で直近 5 曲に同じ主旋律の音色がある割合)。指紋の主旋律の音色は lead + 層のトラック
(`lead + lead_oct HouseOrgan` など)、音色の呼び名はプリセット + 作りの違い (`lead_layers::sig`。ユニゾンの数・サブ・osc2・デューティ)。

| ジャンル | 主旋律の音色の種類 前 → 後 | 直近 5 曲に同じ 前 → 後 |
|---|---|---|
| ハウス | 3 → 23 | 81% → 14% |
| ユーロビート | 1 → 12 | 100% → 27% |
| トランス | 2 → 17 | 91% → 20% |
| EDM | 2 → 17 | 91% → 24% |
| テクノ | 3 → 25 | 83% → 15% |
| ディープハウス | 2 → 18 | 93% → 21% |
| ダブステップ | 1 → 26 | 100% → 11% |
| シンセウェーブ | 2 → 26 | 95% → 11% |
| チップチューン | 2 → 42 | 92% → 13% |
| ニューディスコ | 1 → 26 | 100% → 11% |

- 全組み合わせのソロ (`lead_stands_out` 等とは別に `lead_layers_sane`): 合計の RMS が基準の組と -0.7〜+1.4 dB、層の大きさが目標 ±1.8 dB、
  2〜8 kHz の割合の増え +2.4 dB 以下 (ハウスのオルガン + `lead_oct`)、モノラル化 -1.09 dB 以内
- 主旋律の音色の種類が組の数より少ないのは、100 曲で出なかった組 (トランス・EDM は 18 通りのうち 17)
- 曲全体 (`song_levels_report`、9 ジャンル × `SEEDS`): RMS -16.5〜-14.3 dBFS (前後の差は曲ごとに最大 0.07 dB)、peak -1.0
- 全組み合わせのソロ (`lead_layers_sane`、9 ジャンル): RMS は基準の組 ±1.5 dB 以内、層の大きさは目標 ±3 dB 以内、2〜8 kHz の増えは
  +3 dB 以内、モノラル化は -1.5 dB 以内 (芯だけで下回るトランスの trance_lead・EDM の FM ブラスは芯より悪くしない)
- 芯の候補の音量 (同じフレーズのソロ): ニューディスコ disco_vox / 明るい / 厚い = -22.2 / -22.5 / -22.3 dBFS (2〜8 kHz -8.4 / -8.3 / -10.6 dB、モノラル化 -0.40 / -0.25 / -0.51 dB)、ダブステップ dub_lead / 中空 / 広い = -22.0 / -21.6 / -22.2 dBFS、シンセウェーブ synth_lead / 矩形波 /
  オクターブの saw = -17.4 / -18.0 / -17.8 dBFS、チップチューン 25 % / 12.5 % / 50 % = -21.9 / -22.2 / -21.8 dBFS
- 芯の候補の違い (同じフレーズのソロ、2〜8 kHz の割合 dB): ダブステップ -9.8 / -10.0 / -10.1 (中空は 1 オクターブ下の倍音が奇数次だけ、広いは
  広がり (1 − L/R 相関) が大きい: モノラル化 -0.65 / -0.85 / -0.97 dB)、シンセウェーブ -9.7 / -11.3 / -7.4 (オクターブの saw が最も明るい)、
  チップチューン 25 % / 12.5 % / 50 % = -6.0 / -3.5 / -8.2
- 負荷: 層の入った曲は描画が少し重くなる (`bench --priority normal --no-fx` で測れる)
- ユーロビートの `euro_sabi_vs_riff` を seed 1〜40 で (`SABI_SEEDS=40`): 落ちるのは 8 曲 (main) → 4 曲 (seed 19・23・36 は倍音の密度が
  リフを下回る、22 は頭 − 胴 3.4 dB)。密度が下回るのはどれもリフが euro_thick_lead で、リフの密度が揺らぎで 1564〜3592 Hz と大きく
  動く曲。回帰テストは `SEEDS` の 5 曲のまま

## 上物の音色の候補 (主旋律以外、2026-12)

要望: 「今の音源数だと似たパターンが多くて曲のバリエーションが広くないから、組み合わせ爆発を意図的に起こしてマンネリ感を消したい」
「特に選択肢が 1, 2 個しかないもので音作りに幅があり今のパラメータでも十分作れるものを増やしたい」。前節 (プリセットの追加) は
1 → 2 種類にしただけで、後から足したジャンルの上物の音色の組は 100 曲で 3〜42 種類 (docs/variety.md)。主旋律 (`lead*`・`riff`・
`vox`) とドラムは対象外 (別の作業)。合成エンジンには機能を足さず、EQ のブーストも使わない。

### 作り

2 つを併用した。

- **(a) プリセット 5 種** (`Preset::base` の末尾。既存の値は変えない): `synth_poly_stab`・`disco_synth_stab`・`techno_perc_stab`・
  `deep_chord_stab`・`dub_air_pad`。コード / スタブは既存 2 : 追加 1、ダブステップのパッドは 1 : 1。乱数は役割ごとの専用の系列
  (`preset:<ジャンル>:<役割>`。前節の `preset:<ジャンル>` の並びは変えない)。音量は `*_GAIN` (`new_presets_level_matched`)
- **(b) 型** (`crates/compose-std/src/compose/sound/uppers.rs`): 1 つの音色 (プリセット) の中で、明暗・立ち上がり・声数・デチューン・
  波形の混ぜ方・フィルタのエンベロープ / レゾナンス / LFO・減衰の形を、ジャンルに合う範囲から**離散的な型** (2〜3 種類 + 元の音)
  として曲ごとに 1 つ引く。表 `TABLE` は (トラック, プリセット) ごと (プリセットがジャンル専用なので、型もジャンル間で共有しない。
  元の 5 ジャンルのパッド・プラックは形 (`PAD`・`PLUCK`) を共有するが、当てるプリセットがジャンルごとに違う)
  - 乱数はトラックごとの専用の系列 (`shape:<トラック>`)。先頭の型は元の音 (`素`) で、選ばれた曲は前と同じ PCM
  - トラックを定義した直後 (`define_tracks` の後、オートメーションを書く前) に掛ける。型の値は今の値への倍率・置き換えなので、
    曲ごとのカットオフ・トラックの上書きは保たれる。揺らぎ (`vary`)・強弱とフィルタの動き (`expression`) はその後に掛かる
  - パッド・テクノのスタブ / ドローンのカットオフはセクションでオートメーション (保持・スイープ) するので、その区間ではカットオフの
    違いが消える。型はカットオフだけに頼らず、立ち上がり・osc2・デチューン・声数・LFO・レゾナンス・減衰でも違いを付けた
  - 音量: 型ごとの倍率 (`Shape::gain`) をトラックの音量に掛ける。同じフレーズのソロの RMS を元の音に揃えた値 (複数のプリセットに
    当てる型はその平均)。テスト `upper_shapes_sane` が全ての型を 1 回ずつ描画して、倍率後 ±1.5 dB・peak が 0.88 か元の音の
    peak 以下・有限・無音でないことを見る (`test_jobs::spawn` で並列)
  - 似かよりの指紋 (`sameness_report`) は型を別の音色として数える (`uppers::labels`)
- 相性の悪い組 (`CLASH`。両方が出たら後ろを元の音に戻す):
  - シンセウェーブ: パッド「明るい」とブラス「PWM」(どちらも速く開いた広い持続音で 0.5〜3 kHz に重なり濁る)
  - ニューディスコ: クラビ「ワウ」とギター「遅いワウ」(同じ中域で両方がうねり、刻みの輪郭がぼやける)
  - アルペジオが主旋律を覆う組は、長い型の減衰を 1.6〜2 倍まで (16 分の間隔を超えて重ならない程度) にして表に入れなかった。
    `lead_stands_out` は変えずに通る

### 候補の数 (前 → 後。プリセット × 型。確率は 1 曲で選ばれる割合)

| ジャンル | 役割 | 前 | 後 |
|---|---|---|---|
| シンセウェーブ | bass | synth_bass・synth_saw_bass (1/2) = 2 | 2 × 3 型 (素・丸い・硬い) = 6 |
| | pad / pad2 | 2 / 1 | 2 × 3 (素・スウェル・明るい) = 6 / 3 |
| | chords | synth_brass = 1 | synth_brass (2/3) × 4 (素・柔らか・スタブ・PWM) + synth_poly_stab (1/3) = 5 |
| | arp | synth_arp = 1 | × 3 (素・矩形・saw) = 3 |
| | keys | synth_keys = 1 | × 3 (素・柔らか・ベル) = 3 |
| ニューディスコ | bass | disco_bass = 1 | × 4 (素・シンセ・ミュート・ゴム) = 4 |
| | pad / pad2 | disco_strings = 1 | × 3 (素・柔らか・明るい) = 3 |
| | chords | disco_clav = 1 | disco_clav (2/3) × 3 (素・ワウ・丸い) + disco_synth_stab (1/3) = 4 |
| | gtr | disco_gtr = 1 | × 4 (素・ミュート・クリーン・遅いワウ) = 4 |
| | arp (駆け上がり) | disco_strings = 1 | × 3 (素・明るい・暗い) = 3 |
| | keys | disco_keys = 1 | × 3 (素・明るい・柔らか) = 3 |
| テクノ | bass | techno_bass 8/10・acid (型) = 2 | techno_bass × 3 (素・丸い・パルス) + acid = 4 |
| | pad (ドローン) | 2 | 2 × 4 (素・厚い・静か・揺れ) = 8 |
| | chords | techno_stab = 1 | techno_stab (2/3) × 4 (素・ダブ・硬い・中空) + techno_perc_stab (1/3) = 5 |
| | arp | 2 | 2 × 3 (素・長い・暗い) = 6 |
| | keys | techno_keys = 1 | × 3 (素・ベル・柔らか) = 3 |
| ディープハウス | bass | 2 (キットで決まる) | 2 × 3 (素・丸い・胴) = 6 |
| | pad / pad2 | 2 / 1 | 2 × 3 (素・速い・広い) = 6 / 3 |
| | chords | deep_stab = 1 | deep_stab (2/3) × 3 (素・長い・丸い) + deep_chord_stab (1/3) = 4 |
| | keys | deep_keys = 1 | × 3 (素・ベル・柔らか) = 3 |
| ダブステップ | pad / pad2 | dub_pad = 1 / 1 | dub_pad・dub_air_pad (1/2) × 3 (素・暗い・薄い) = 6 / 3 |
| | chords・keys | 2 (同じ選択) | 2 × 3 (chords: 素・プラック・長い、keys: 素・柔らか・細い) = 6 ずつ (型はトラックごとに独立) |
| | siren | 1 | × 3 (素・速い・遅い。上下の周期) = 3 |
| ハウス | pad | 2 | 2 × 3 (素・速い・広い) = 6 |
| トランス | bass | rolling 2/3・acid = 2 | rolling × 3 (素・丸い・硬い) + acid = 4 |
| | chords | gate 3/4・gate pad = 2 | gate × 3 (素・厚い・暗い。ゲートのリリースは型なので変えない) + gate pad = 4 |
| | arp | pluck 2/3・bell = 2 | pluck × 3 (素・長い・暗い) + bell = 4 |
| | pad | 2 | 2 × 3 = 6 |
| EDM | chords | 2 | 2 × 3 (素・長い・暗い) = 6 |
| | arp | pluck = 1 | × 3 (素・長い・暗い) = 3 |
| | pad | 2 | 2 × 3 = 6 |
| ユーロビート | bass | octave 1/3・FM 2/3 = 2 | octave × 3 (素・丸い・硬い) + FM × 3 (素・硬い・丸い) = 6 |
| | chords | euro_brass = 1 | × 4 (素・厚い・暗い・短い。立ち上がりは型なので変えない) = 4 |
| | arp | ks・三角波 = 2 | ks × 3 (素・明るい・こもる) + 三角波 = 4 |
| | pad | 2 | 2 × 3 = 6 |
| チップチューン | tri | chip_tri = 1 | × 3 (素・ビブラート・しゃくり。2A03 の三角波は音量・音色が変えられないので音程の動きだけ) = 3 |
| | arp | pulse12・pwm sweep = 2 | pulse12 × 3 (12.5%・25%・50% のデューティ) + pwm sweep = 4 |

そのまま (3 以上ある、または型): ハウスの bass・chords (3〜4)、EDM の bass (3)、ダブステップのウォブル / リース (`vary` も掛けない型) と
サブ、テクノのアシッド・ランブル、楽器系の音源 (`ep`・`pno`・`str`・`gtr` など。ジャンル間で共有する音源なので型を足さなかった)。

### 型と元の音の違い (`upper_shape_report`、`new_sounds_sane` と同じフレーズのソロ。値は 型 / 素)

RMS の差は倍率を掛ける前 (→ 型の倍率)。重心・アタック・減衰・広がりの定義は前節 (`new_preset_report`) と同じ。pad2 は pad と同じ値なので
省いた。重心は低い帯に引っ張られるので、高域だけを変える型 (明るい / 暗い) は数十 Hz しか動かない (聴感の明暗は 1.5〜2 倍のカットオフの差)。

| track | preset | 型 | RMS の差 → 倍率 | 重心 Hz | アタック ms | 減衰 ms | 広がり |
|---|---|---|---|---|---|---|---|
| bass | SynthBass | 丸い | -0.7  → ×1.12 | 94 / 113 | 20 / 15 | 1645 / 1645 | 0.00 / 0.00 |
| bass | SynthBass | 硬い | -5.0  → ×1.58 | 121 / 113 | 15 / 15 | 80 / 1645 | 0.00 / 0.00 |
| bass | SynthSawBass | 丸い | -1.3  → ×1.12 | 84 / 110 | 0 / 0 | 395 / 175 | 0.02 / 0.02 |
| bass | SynthSawBass | 硬い | -2.9  → ×1.58 | 121 / 110 | 0 / 0 | 125 / 175 | 0.02 / 0.02 |
| pad | SynthPad | スウェル | -2.6  → ×1.42 | 484 / 508 | 135 / 135 | 1025 / 1025 | 0.21 / 0.17 |
| pad | SynthPad | 明るい | +2.9  → ×0.67 | 497 / 508 | 40 / 135 | 1610 / 1025 | 0.12 / 0.17 |
| pad | SynthPolyPad | スウェル | -4.0  → ×1.42 | 472 / 459 | 155 / 110 | 700 / 655 | 0.61 / 0.31 |
| pad | SynthPolyPad | 明るい | +4.5  → ×0.67 | 460 / 459 | 40 / 110 | 1375 / 655 | 0.18 / 0.31 |
| chords | SynthBrass | 柔らか | +0.0  → ×1.00 | 479 / 484 | 45 / 15 | 1555 / 1510 | 0.16 / 0.16 |
| chords | SynthBrass | スタブ | -2.8  → ×1.38 | 510 / 484 | 15 / 15 | 1610 / 1510 | 0.17 / 0.16 |
| chords | SynthBrass | PWM | -1.0  → ×1.12 | 561 / 484 | 15 / 15 | 800 / 1510 | 0.12 / 0.16 |
| arp | SynthArp | 矩形 | +2.8  → ×0.72 | 462 / 554 | 0 / 0 | 105 / 85 | 0.00 / 0.00 |
| arp | SynthArp | saw | -3.9  → ×1.57 | 588 / 554 | 0 / 0 | 95 / 85 | 0.00 / 0.00 |
| keys | SynthKeys | 柔らか | +1.7  → ×0.82 | 383 / 387 | 0 / 0 | 635 / 635 | 0.00 / 0.00 |
| keys | SynthKeys | ベル | +1.2  → ×0.87 | 384 / 387 | 0 / 0 | 900 / 635 | 0.00 / 0.00 |
| bass | DiscoBass | シンセ | -1.1  → ×1.14 | 138 / 116 | 15 / 10 | 1645 / 1655 | 0.00 / 0.00 |
| bass | DiscoBass | ミュート | -5.8  → ×1.95 | 115 / 116 | 10 / 10 | 1650 / 1655 | 0.00 / 0.00 |
| bass | DiscoBass | ゴム | +0.6  → ×0.93 | 137 / 116 | 10 / 10 | 1655 / 1655 | 0.00 / 0.00 |
| pad | DiscoStrings | 柔らか | -1.1  → ×1.14 | 514 / 559 | 130 / 130 | 1040 / 850 | 0.28 / 0.29 |
| pad | DiscoStrings | 明るい | +1.0  → ×0.89 | 571 / 559 | 80 / 130 | 370 / 850 | 0.29 / 0.29 |
| arp | DiscoStrings | 明るい | +0.4  → ×0.95 | 564 / 559 | 135 / 130 | 225 / 850 | 0.26 / 0.29 |
| arp | DiscoStrings | 暗い | -0.3  → ×1.04 | 502 / 559 | 165 / 130 | 460 / 850 | 0.28 / 0.29 |
| chords | DiscoClav | ワウ | +0.4  → ×0.95 | 673 / 607 | 0 / 0 | 185 / 185 | 0.00 / 0.00 |
| chords | DiscoClav | 丸い | +2.8  → ×0.72 | 463 / 607 | 0 / 0 | 225 / 185 | 0.00 / 0.00 |
| gtr | DiscoGtr | ミュート | -2.3  → ×1.30 | 1216 / 1397 | 0 / 0 | 1010 / 1175 | 0.00 / 0.00 |
| gtr | DiscoGtr | クリーン | -1.7  → ×1.22 | 1178 / 1397 | 0 / 0 | 1525 / 1175 | 0.00 / 0.00 |
| gtr | DiscoGtr | 遅いワウ | +0.1  → ×0.99 | 1453 / 1397 | 0 / 0 | 585 / 1175 | 0.00 / 0.00 |
| keys | DiscoKeys | 明るい | +0.4  → ×0.95 | 824 / 676 | 0 / 0 | 1270 / 1635 | 0.00 / 0.00 |
| keys | DiscoKeys | 柔らか | +0.8  → ×0.91 | 512 / 676 | 0 / 0 | 1610 / 1635 | 0.00 / 0.00 |
| bass | TechnoBass | 丸い | +0.4  → ×0.95 | 90 / 109 | 20 / 20 | 1645 / 1645 | 0.00 / 0.00 |
| bass | TechnoBass | パルス | +3.6  → ×0.66 | 118 / 109 | 0 / 20 | 1655 / 1645 | 0.00 / 0.00 |
| pad | TechnoDrone | 厚い | -0.0  → ×0.94 | 458 / 460 | 125 / 140 | 1095 / 415 | 0.24 / 0.32 |
| pad | TechnoDrone | 静か | -2.2  → ×1.20 | 448 / 460 | 140 / 140 | 25 / 415 | 0.31 / 0.32 |
| pad | TechnoDrone | 揺れ | +0.7  → ×0.93 | 495 / 460 | 140 / 140 | 415 / 415 | 0.32 / 0.32 |
| pad | TechnoPulseDrone | 厚い | +1.1  → ×0.94 | 493 / 484 | 140 / 140 | 165 / 435 | 0.17 / 0.45 |
| pad | TechnoPulseDrone | 静か | -1.7  → ×1.20 | 460 / 484 | 140 / 140 | 50 / 435 | 0.43 / 0.45 |
| pad | TechnoPulseDrone | 揺れ | +0.5  → ×0.93 | 528 / 484 | 140 / 140 | 435 / 435 | 0.45 / 0.45 |
| chords | TechnoStab | ダブ | +4.4  → ×0.60 | 564 / 633 | 0 / 0 | 345 / 90 | 0.31 / 0.29 |
| chords | TechnoStab | 硬い | -1.0  → ×1.12 | 718 / 633 | 0 / 0 | 60 / 90 | 0.27 / 0.29 |
| chords | TechnoStab | 中空 | +2.2  → ×0.78 | 512 / 633 | 0 / 0 | 80 / 90 | 0.00 / 0.29 |
| arp | TechnoPluck | 長い | +3.1  → ×0.71 | 650 / 635 | 0 / 0 | 185 / 105 | 0.00 / 0.00 |
| arp | TechnoPluck | 暗い | -1.3  → ×1.09 | 540 / 635 | 0 / 0 | 85 / 105 | 0.00 / 0.00 |
| arp | TechnoFmPluck | 長い | +2.9  → ×0.71 | 424 / 437 | 0 / 0 | 155 / 105 | 0.00 / 0.00 |
| arp | TechnoFmPluck | 暗い | -0.2  → ×1.09 | 425 / 437 | 0 / 0 | 105 / 105 | 0.00 / 0.00 |
| keys | TechnoKeys | ベル | -1.7  → ×1.22 | 653 / 433 | 0 / 0 | 495 / 490 | 0.00 / 0.00 |
| keys | TechnoKeys | 柔らか | -0.2  → ×1.02 | 416 / 433 | 0 / 0 | 375 / 490 | 0.00 / 0.00 |
| bass | DeepSubBass | 丸い | -0.5  → ×1.10 | 79 / 82 | 25 / 25 | 1630 / 1630 | 0.00 / 0.00 |
| bass | DeepSubBass | 胴 | +0.2  → ×0.97 | 83 / 82 | 25 / 25 | 1605 / 1630 | 0.00 / 0.00 |
| bass | DeepRollBass | 丸い | -1.2  → ×1.10 | 97 / 113 | 20 / 20 | 1640 / 1640 | 0.00 / 0.00 |
| bass | DeepRollBass | 胴 | +0.4  → ×0.97 | 124 / 113 | 20 / 20 | 1640 / 1640 | 0.00 / 0.00 |
| pad | DeepPad | 速い | +1.7  → ×0.83 | 394 / 397 | 135 / 120 | 805 / 670 | 0.26 / 0.27 |
| pad | DeepPad | 広い | -1.1  → ×1.11 | 396 / 397 | 140 / 120 | 285 / 670 | 0.45 / 0.27 |
| pad | DeepStringPad | 速い | +1.3  → ×0.83 | 431 / 445 | 135 / 135 | 1290 / 1055 | 0.36 / 0.40 |
| pad | DeepStringPad | 広い | -0.6  → ×1.11 | 451 / 445 | 135 / 135 | 615 / 1055 | 0.49 / 0.40 |
| chords | DeepStab | 長い | +3.7  → ×0.65 | 414 / 416 | 0 / 0 | 210 / 110 | 0.00 / 0.00 |
| chords | DeepStab | 丸い | -0.2  → ×1.02 | 399 / 416 | 0 / 0 | 105 / 110 | 0.00 / 0.00 |
| keys | DeepKeys | ベル | +0.2  → ×0.98 | 407 / 394 | 5 / 0 | 635 / 635 | 0.00 / 0.00 |
| keys | DeepKeys | 柔らか | -0.2  → ×1.02 | 384 / 394 | 0 / 0 | 900 / 635 | 0.00 / 0.00 |
| pad | DubPad | 暗い | -2.3  → ×1.22 | 426 / 477 | 135 / 135 | 190 / 1025 | 0.36 / 0.35 |
| pad | DubPad | 薄い | +0.0  → ×0.98 | 480 / 477 | 140 / 135 | 125 / 1025 | 0.79 / 0.35 |
| pad | DubAirPad | 暗い | -0.6  → ×1.22 | 399 / 406 | 120 / 135 | 85 / 85 | 0.38 / 0.37 |
| pad | DubAirPad | 薄い | +0.6  → ×0.98 | 432 / 406 | 135 / 135 | 270 / 85 | 0.74 / 0.37 |
| chords | DubKeys | プラック | -3.8  → ×1.49 | 394 / 387 | 5 / 5 | 245 / 635 | 0.00 / 0.00 |
| chords | DubKeys | 長い | +1.7  → ×0.81 | 382 / 387 | 5 / 5 | 950 / 635 | 0.00 / 0.00 |
| chords | DubBellKeys | プラック | -3.1  → ×1.49 | 434 / 418 | 0 / 0 | 300 / 490 | 0.00 / 0.00 |
| chords | DubBellKeys | 長い | +1.9  → ×0.81 | 408 / 418 | 0 / 0 | 1025 / 490 | 0.00 / 0.00 |
| keys | DubKeys | 柔らか | -0.2  → ×1.03 | 384 / 387 | 5 / 5 | 635 / 635 | 0.00 / 0.00 |
| keys | DubKeys | 細い | -2.0  → ×1.24 | 389 / 387 | 5 / 5 | 375 / 635 | 0.00 / 0.00 |
| keys | DubBellKeys | 柔らか | -0.3  → ×1.03 | 407 / 418 | 0 / 0 | 640 / 490 | 0.00 / 0.00 |
| keys | DubBellKeys | 細い | -1.7  → ×1.24 | 425 / 418 | 0 / 0 | 375 / 490 | 0.00 / 0.00 |
| siren | DubSiren | 速い | -0.0  → ×1.00 | 534 / 534 | 15 / 15 | 1640 / 1650 | 0.00 / 0.00 |
| siren | DubSiren | 遅い | +0.0  → ×1.00 | 533 / 534 | 15 / 15 | 1645 / 1650 | 0.00 / 0.00 |
| pad | WarmPad | 速い | +2.3  → ×0.81 | 500 / 472 | 130 / 140 | 35 / 875 | 0.22 / 0.23 |
| pad | WarmPad | 広い | -0.8  → ×1.06 | 472 / 472 | 125 / 140 | 830 / 875 | 0.24 / 0.23 |
| pad | PwmPad | 速い | +1.1  → ×0.81 | 546 / 535 | 105 / 130 | 1220 / 795 | 0.67 / 0.64 |
| pad | PwmPad | 広い | -0.5  → ×1.06 | 503 / 535 | 145 / 130 | 770 / 795 | 0.61 / 0.64 |
| pad | Pad | 速い | +1.6  → ×0.81 | 576 / 530 | 120 / 135 | 565 / 1185 | 0.33 / 0.30 |
| pad | Pad | 広い | -0.5  → ×1.06 | 532 / 530 | 120 / 135 | 595 / 1185 | 0.31 / 0.30 |
| pad | SweepPad | 速い | +1.6  → ×0.81 | 531 / 533 | 120 / 140 | 875 / 785 | 0.31 / 0.31 |
| pad | SweepPad | 広い | -0.3  → ×1.06 | 526 / 533 | 120 / 140 | 20 / 785 | 0.30 / 0.31 |
| pad | DarkPad | 速い | +2.8  → ×0.81 | 339 / 335 | 110 / 135 | 1145 / 710 | 0.26 / 0.27 |
| pad | DarkPad | 広い | -0.8  → ×1.06 | 339 / 335 | 135 / 135 | 70 / 710 | 0.26 / 0.27 |
| pad | GlassPad | 速い | -0.0  → ×0.97 | 578 / 573 | 105 / 105 | 1485 / 955 | 0.47 / 0.44 |
| pad | GlassPad | 広い | +0.1  → ×1.06 | 579 / 573 | 140 / 105 | 955 / 955 | 0.46 / 0.44 |
| pad | StringPad | 速い | +0.6  → ×0.97 | 590 / 541 | 110 / 130 | 230 / 1170 | 0.40 / 0.34 |
| pad | StringPad | 広い | -0.7  → ×1.06 | 546 / 541 | 135 / 130 | 1025 / 1170 | 0.36 / 0.34 |
| pad | ChoirPad | 速い | +1.4  → ×0.81 | 929 / 881 | 110 / 120 | 835 / 790 | 0.29 / 0.29 |
| pad | ChoirPad | 広い | -0.3  → ×1.06 | 865 / 881 | 170 / 120 | 605 / 790 | 0.28 / 0.29 |
| bass | TranceRollingBass | 丸い | -1.6  → ×1.12 | 90 / 114 | 20 / 20 | 1640 / 1645 | 0.00 / 0.00 |
| bass | TranceRollingBass | 硬い | -3.8  → ×1.58 | 126 / 114 | 15 / 20 | 80 / 1645 | 0.00 / 0.00 |
| chords | TranceGate | 厚い | +0.1  → ×0.99 | 583 / 597 | 5 / 5 | 1035 / 770 | 0.30 / 0.31 |
| chords | TranceGate | 暗い | -0.2  → ×1.02 | 565 / 597 | 0 / 5 | 770 / 770 | 0.31 / 0.31 |
| arp | TrancePluck | 長い | +2.7  → ×0.76 | 798 / 799 | 0 / 0 | 175 / 100 | 0.27 / 0.29 |
| arp | TrancePluck | 暗い | -0.4  → ×1.08 | 712 / 799 | 0 / 0 | 100 / 100 | 0.29 / 0.29 |
| arp | Pluck | 長い | +2.3  → ×0.76 | 649 / 678 | 0 / 0 | 310 / 145 | 0.27 / 0.27 |
| arp | Pluck | 暗い | -0.9  → ×1.08 | 571 / 678 | 0 / 0 | 110 / 145 | 0.28 / 0.27 |
| chords | Pluck | 長い | +2.3  → ×0.76 | 649 / 678 | 0 / 0 | 310 / 145 | 0.27 / 0.27 |
| chords | Pluck | 暗い | -0.9  → ×1.08 | 571 / 678 | 0 / 0 | 110 / 145 | 0.28 / 0.27 |
| chords | BigroomPluck | 長い | +2.2  → ×0.76 | 641 / 678 | 0 / 0 | 185 / 125 | 0.37 / 0.37 |
| chords | BigroomPluck | 暗い | -0.6  → ×1.08 | 597 / 678 | 0 / 0 | 110 / 125 | 0.37 / 0.37 |
| bass | FmBass | 硬い | -0.2  → ×1.02 | 199 / 153 | 15 / 10 | 1620 / 1645 | 0.00 / 0.00 |
| bass | FmBass | 丸い | +1.3  → ×0.86 | 112 / 153 | 10 / 10 | 1650 / 1645 | 0.00 / 0.00 |
| bass | EuroBass | 丸い | -0.4  → ×1.12 | 104 / 119 | 20 / 15 | 160 / 1645 | 0.00 / 0.00 |
| bass | EuroBass | 硬い | -4.3  → ×1.58 | 129 / 119 | 15 / 15 | 40 / 1645 | 0.00 / 0.00 |
| chords | EuroBrass | 厚い | +0.9  → ×0.90 | 533 / 589 | 10 / 10 | 1640 / 1235 | 0.11 / 0.18 |
| chords | EuroBrass | 暗い | -0.4  → ×1.05 | 541 / 589 | 10 / 10 | 1235 / 1235 | 0.18 / 0.18 |
| chords | EuroBrass | 短い | -4.4  → ×1.66 | 618 / 589 | 10 / 10 | 1630 / 1235 | 0.18 / 0.18 |
| arp | KsPluck | 明るい | +0.3  → ×0.97 | 1745 / 1650 | 0 / 0 | 1655 / 1655 | 0.00 / 0.00 |
| arp | KsPluck | こもる | -0.6  → ×1.07 | 1465 / 1650 | 0 / 0 | 1655 / 1655 | 0.00 / 0.00 |
| tri | ChipTri | ビブラート | +0.0  → ×1.00 | 456 / 456 | 0 / 0 | 1485 / 1455 | 0.00 / 0.00 |
| tri | ChipTri | しゃくり | -0.0  → ×1.00 | 455 / 456 | 0 / 0 | 1075 / 1455 | 0.00 / 0.00 |
| arp | ChipPulse12 | 25% | +2.4  → ×0.76 | 754 / 1112 | 0 / 0 | 1655 / 1650 | 0.00 / 0.00 |
| arp | ChipPulse12 | 50% | +3.7  → ×0.65 | 587 / 1112 | 0 / 0 | 1655 / 1650 | 0.00 / 0.00 |

追加したプリセット (`new_preset_report`。値は 追加 / 既存):

| 追加 | 既存 | RMS の差 → 倍率 | 重心 Hz | アタック ms | 減衰 ms | 広がり |
|---|---|---|---|---|---|---|
| `synth_poly_stab` | `synth_brass` | −4.3 dB → ×1.64 | 535 / 484 | 0 / 15 | 970 / 1510 | 0.25 / 0.16 |
| `disco_synth_stab` | `disco_clav` | −3.0 dB → ×1.41 | 445 / 607 | 0 / 0 | 1505 / 185 | 0.31 / 0.00 |
| `techno_perc_stab` | `techno_stab` | +4.5 dB → ×0.60 | 423 / 633 | 0 / 0 | 60 / 90 | 0.00 / 0.29 |
| `deep_chord_stab` | `deep_stab` | −5.5 dB → ×1.88 | 515 / 416 | 0 / 0 | 175 / 110 | 0.35 / 0.00 |
| `dub_air_pad` | `dub_pad` | +1.2 dB → ×0.87 | 406 / 477 | 135 / 135 | 85 / 1025 | 0.37 / 0.35 |

### 前後

- 似かより (`sameness_report`、100 曲、main 9634dba → 後): 音色の組の種類 / 最頻の組の曲数は synthwave 20 / 12 → 100 / 1、
  nu-disco 3 / 36 → 100 / 1、deep house 42 / 8 → 100 / 1、techno 71 / 4 → 99 / 2、dubstep 26 / 14 → 97 / 2、chiptune 23 / 9 → 64 / 5、
  EDM 96 / 3 → 100 / 1、trance 99 / 2 → 100 / 1 (house・euro-beat は前から 100 / 1)。役割ごとのエントロピーは docs/variety.md 8 章
- main ecc9bcc (ドラムの部品の変種・主旋律の層の残り) を取り込んだ後: 音色の組は 10 ジャンルとも 100 / 1。上物の役割ごとのエントロピーは取り込みの前後で同じ
- 曲全体 (`uppers_mix_report`、10 ジャンル × `SEEDS` の 5 曲): RMS −16.5〜−14.3 dBFS (前 −16.5〜−14.3)、peak は全曲 −1.00 dBFS、
  曲ごとの RMS の差は最大 0.31 dB (house seed 20261210)。120–500 Hz の割合の変化は −0.6〜+0.2 dB (濁りは増えない)、
  モノラル化の低下の変化は ±0.35 dB 以内
- `lead_stands_out`・`master_highs` (deep house は明るくする型を入れていない)・`stereo_width_and_mono`・各ジャンルの `*_sound` /
  `*_shape` / `*_loudness`・`melody_parts_per_genre`・`timbre_varies_per_seed`・主旋律の層のテストは、テストを変えずに通る
- 同じ seed で変わるのは上物のトラックの音源の値と音量 (と、それに追従する `balance` の hold・`expression` のフィルタの LFO の配置)
  だけ。音符・構成・主旋律の音色・ドラムは同じ。保存済みの譜面 (`examples/*.yaml`・`tests/fixtures/*.yaml`) は既存のプリセットの
  値を変えていないので PCM は変わらない

### 見送ったもの

- 型を 1 つにまとめた候補: シンセウェーブの鍵盤の「短い」「広い (2 声)」、チップチューンの三角波の「スタッカート」は、RMS を揃える倍率で
  頭の peak が元の音を超えた (三角波は音量を持たないので短くすると −13 dB)
- ダブステップのウォブル / リース・サブ、テクノのアシッド (パターンで決まる型)、ユーロビートのサビの主旋律 (主旋律の担当)
- 楽器系の音源 (`ep`・`pno`・`str`・`gtr`・`gtr2`・EDM / トランスの `keys` のピアノなど。2 種類) はジャンル間で共有する音源なので、
  ジャンル専用の型を付ける場所が無い。増やすならジャンルごとの楽器系の変種から
- 聴感での確認はしていない (型の名前と数値は単体の計測から)

## エフェクトのチェーンの型 (2026-12)

要望: 「組み合わせ爆発を意図的に起こしてマンネリ感を消したい」の 4 番目。今までチェーンはジャンルで組んだ固定の並びで、曲ごとに
変わるのは揺れ物 1 つ (曲の全上物で共有) と値の揺らぎ (`vary`) だけだった。後から足した 5 ジャンル (synthwave・nu-disco・
deep-house・techno・dubstep) はパッドのチェーンが全曲同じだった。

### 仕組み (`crates/compose-std/src/compose/sound/chains.rs`)

上物の役割 (主旋律・パッド・コード・鍵盤・アルペジオ・歌メロ) ごとに専用の乱数 (`chain:<役割>`) で型を引き、ジャンルで組んだ
チェーンを書き換える。値の揺らぎ (`vary`) の後に掛けるので、型で替えない段の値は今までと同じ (段を足し引きしても揺らぎの
乱数の並びがずれない)。音符・構成・音色・ドラムは変わらない。

| 次元 | 型 | 掛け方 |
|---|---|---|
| 揺れ物 | コーラス・フェイザー・フランジャー・トレモロ・なし・今のまま | 今の揺れ物の段を差し替える (量は今の mix から逆算)。無ければ Comp・Duck・Delay・Reverb・Width の前に足す。主旋律は揺れ物がある音色だけ差し替える |
| リバーブ | ホール (今のまま)・プレート (大きさ × 0.75・damp 0.15・プリディレイ 0) | 今のチェーンにリバーブがあるトラックだけ |
| 送り | × 0.8 / 0.85 / 1.0 | リバーブの mix に掛ける |
| ディレイ | 8 分・付点 8 分・今のまま・なし | 時間は拍なので BPM に同期する。オートメーション (`fx.delay.*`) があるトラックは外さない |
| 質感 | クリーン・暖かい (Drive 1.5・mix 0.2、音量 × 0.9)・薄いビットクラッシュ (10 bit・1/2・mix 0.15)・暗い (EQ のローパス 8 kHz) | 歪み / クラッシュが既にあるトラックには足さない。EQ はブーストしない |

役割ごとの候補 (ジャンルの型を保つため、ジャンルで絞る):

| 役割 | 揺れ物 | リバーブ | 送り | ディレイ | 質感 |
|---|---|---|---|---|---|
| 主旋律 (`lead` と層・`riff`・`lead_alt`) | コーラス・フェイザー・なし (後から足した 5 ジャンルとユーロビートは今のまま) | ホール | 1.0 | 今のまま | クリーン |
| パッド (`pad`・`str`) | コーラス・フェイザー (techno・deep-house・dubstep・nu-disco はコーラスか今のまま、synthwave は今のまま) | ホール | 0.8・1.0 | 8 分・付点 8 分・なし | クリーン・暗い (techno・dubstep は暖かいも) |
| コード (`chords`・`gtr` など) | コーラス・フェイザー・フランジャー・トレモロ・なし (trance はトレモロ無し、synthwave は今のまま) | プレート・ホール | 0.8・1.0 | 8 分・付点 8 分・なし (dubstep は今のまま) | クリーン・暖かい・暗い (techno・dubstep はクラッシュも) |
| 鍵盤 (`keys`・`ep`・`pno` など) | コードと同じ | プレート・ホール | 0.8・1.0 | 付点 8 分・なし | コードと同じ |
| アルペジオ (`arp`・`pizz`) | コーラス・フェイザー・フランジャー・なし | プレート・ホール | 0.8・1.0 | 8 分・付点 8 分 | コードと同じ |
| 歌メロ (`vox`・`lead2`) | 今のまま | プレート・ホール | 0.85・1.0 | 今のまま | クリーン |

- まとまり: 揺れ物が掛かる役割は 1 曲 3 つまで、種類は 2 つまで (超えた役割は揺れ物なし。主旋律・パッドから順に数える)。
  ジャンルの型のコーラス (synthwave) も数える
- 対象外: キック・ベース・ドラム・変わり目の FX (空間系を足さない。低域とモノラル互換を保つ)、チップチューン (2A03 の型。
  エフェクトは今のまま)。マスターのチェーンは変えない
- ジャンルの型: trance のゲート (トレモロを重ねない)、dubstep のダブのディレイ (コード) とウォブル (ベースなので対象外)、
  synthwave のパッド・コードのコーラスとゲートリバーブ風の質感 (今のまま)、ハウスのオルガン・エレピのトレモロ (楽器の揺れ。重ねない)

### 弾いた組 (計測で落ちたもの)

| 組 | 落ちた所 | 対処 |
|---|---|---|
| ピンポン / 左右同じのディレイの型 | 曲の Side − Mid が −10.5 dB を割った (techno・eurobeat・nu-disco) | ディレイの型は時間だけ |
| パッドのプレート・ルーム | 短い尾で曲の Side が下がった | パッドはホールのまま |
| 後から足したジャンルのパッドのフェイザー・フランジャー | 曲の Side が 1.2〜1.8 dB 下がった (techno・nu-disco seed 2) | コーラスか今のまま |
| パッドのフランジャー | 持続音を櫛で削り、ギャップの「間」が 5.9 dB (< 6) に浅くなった (eurobeat seed 4) | パッドはコーラス・フェイザー |
| 主旋律の揺れ物 (後から足した 5 ジャンル) | ドロップの主旋律と伴奏の差が 2 dB を割った (techno seed 2) | 今のまま |
| ユーロビートの主旋律のフェイザー → コーラス | サビの頭 − 胴が 3.5 dB を割った (seed 2) | 今のまま |
| 揺れ物の無い主旋律に揺れ物を足す | lead_alt・主旋律の層との音量の釣り合いが崩れた (house seed 11・FM ベル) | 揺れ物がある音色だけ差し替える |
| 主旋律のプレート・送り × 0.85 | 層の 2〜8 kHz が芯より 3 dB 以上増えた (deep-house の deep_stab + lead_dbl) | ホール・1.0 |
| 歌メロの揺れ物なし | trance seed 2 のビルドで歌メロが −3.5 dB | 今のまま |
| 4 分のディレイ・送り × 1.2・鍵盤の 8 分のディレイ | 1 拍のギャップにエコーが落ち、「間」が浅くなった (trance seed 2) | 入れない |

### 前後

- チェーンの組の種類 / 最頻の組の曲数 (`sameness_report`、100 曲): synthwave 38 / 14 → 100 / 1、nu-disco 25 / 16 → 100 / 1、
  deep-house 14 / 20 → 100 / 1、techno 76 / 5 → 100 / 1、dubstep 37 / 10 → 100 / 1、edm 92 / 3 → 100 / 1、trance 94 / 2 → 100 / 1、
  house 100 / 1・eurobeat 99 / 2 → 100 / 1、chiptune 4 / 41 (変えていない)。役割ごとのエントロピーは docs/variety.md 11 章
- 曲全体 (`uppers_mix_report`、10 ジャンル × 5 曲、前 = チェーンの型なし): RMS −16.8〜−14.7 dBFS (曲ごとの差 −0.40〜+0.21 dB)、
  peak −1.00、120–500 Hz の割合の差 −0.18〜+0.08 dB、モノラル化の低下は最大 −1.40 dB (edm)
- 負荷 (`bench --priority normal` で測れる): 段を足すのは質感の Drive / Crush と揺れ物 1 つまでにして、描画を重くしない

### 聴く場所

house・nu-disco・synthwave の seed 1 と 2 のドロップで、コードとパッドの揺れ物 (コーラス ↔ フェイザー / なし)、コードのディレイ (今のまま ↔ 8 分)、暗い質感 (ローパス)
の違い。nu-disco seed 2 の鍵盤 (フランジャー + 暗い)・アルペジオ (暖かい)。

### 見送ったこと

- リバーブのルーム・ゲートリバーブ風の型、ピンポン / モノのディレイ: 広がり (Side − Mid) とギャップの間で落ちた
- 主旋律の質感・ディレイの型: 主旋律の聞き取りと層の釣り合いを優先
- 聴感での確認はしていない (計測のみ)

## ステップ型 LFO (`step`、2026-12)

ユーザーが共有した技法 (ステップシーケンサー型の LFO を 16 分で刻み、ローパスのカットオフ + レゾナンスに掛ける) のための音源の機能。
書式は [score_format.md](score_format.md)「ステップ型 LFO (`step`)」、設計と記録は docs/preset_plan.md 5 章・docs/plugins.md 4.1.36。**作曲はまだ使っていない**。

- 掛け先: `mods` の `src: step` → `cutoff` (オクターブ)・`reso` (新しい行き先)・`amp` (ゲート。値 0 / -1、depth 1)。サチュレーターは
  エフェクトの `drive` を段差のオートメーション (同じ拍に点を 2 つ) で刻む (音源の機能は使わない)。
- 使うパートの決定: アルペジオ・シーケンス・コードのスタブ・パッド (パッドは音量のゲート)。
- 位相は曲頭からの拍 (和音の全部の音・DJ の繋ぎで揃う)。段の切り替えは最短 4 ms で均す (`glide` で長くできる)。
- セクションのカットオフの掃引 (`filter.cutoff` のオートメーション) とは足し合わせになる: 掃引が基準のカットオフを動かし、step がその上で
  ±depth オクターブ刻む。掃引を閉じきった所でも step の正の段は開くので、閉じた区間を静かにしたいなら `mods.<i>.depth` も一緒に下げる。
- 見本: `examples/step_lfo.yaml` (スタブのカットオフ + レゾナンスに 5 小節目から掃引を重ねる、パッドのゲート)。8 小節の描画で peak -2.7 dBFS・RMS -15.5 dBFS。

## ウェーブテーブル (`wavetable`、2026-12-19)

シンセの差し込み口 (`osc`・`osc2`・`sub`) に差す組み込みのオシレータ (docs/osc_plugin.md 5 章、書き方は docs/score_format.md の「オシレータの差し込み」)。
表は 6 つ、どれも 64 枚の波形 (フレーム) を数式で作り、位置 (`position`、0〜1。変調の `osc1` とオートメーションで動く) で隣どうしを混ぜて読む。
作曲から使っているのは melodic-dubstep のグロウルベース (表 growl、docs/genres/melodic-dubstep.md の 7 章) と、
electro-house のシンクのプラック (表 sync、docs/genres/electro-house.md の 15 章)。

| 表 | 何の音か | 位置 0 → 1 で聞こえ方がどう変わるか | 作り方 |
|---|---|---|---|
| `basic` | 基本の 4 波形 | 柔らかい笛 (sine) → くぐもった木管風 (triangle) → 明るくざらつく (saw、位置 2/3) → 中が抜けた太い音 (square) | 倍音の振幅を 1/3 ごとに直線で補間 |
| `pwm` | パルス幅 | 太い方形 → 鼻にかかる → 細く薄い紙のような音 (幅 5 %) | 幅 50 % → 5 % のパルスの倍音 |
| `growl` | グロウル / ウォブル | サイン → 「ウォ」から「ギャ」へ倍音が増えて明るくなり、後半は潰れて荒くなる | FM (変調は基音 + 2 倍の半分) の深さ 0 → 8、後半は tanh の飽和を 1 → 7 倍 |
| `vowel` | トーキングベース・声っぽいリード | 「ア」→「エ」→「イ」→「オ」→「ウ」と口の形が変わる | 鋸歯の倍音にフォルマント (シンセの `filter.mode: formant` と同じテナーの表) を掛ける。基音 110 Hz のときに表のフォルマントの位置。ほかの高さでは山も同じ比で動く |
| `sync` | ハードシンク | 鋸歯 → 鼻にかかった「キュイーン」と山が上へ動く | 従の鋸歯の周波数を主の 1 → 8 倍にして周期の頭で戻す |
| `clip` | 歪んだスクリーチの素 | 丸い → 角ばって詰まった四角に近い音 | sine の tanh と鋸歯のハードクリップを半分ずつ、強さ 1 → 16 |

測った数 (`cargo test --release -p osc-wavetable -- --nocapture`。48 kHz、4 倍で描いて落とした音):

- 位置 0・0.5・1 のピークの差: basic 0.14 dB、pwm 0.04 dB、growl 0.81 dB、vowel 0.06 dB、sync 1.15 dB、clip 0.07 dB。直流はどれもピークの 0.1 % 未満。
- 位置のオートメーションを 0 と 1 で跳ばしても、二階差分の最大は定常の 1.0〜1.09 倍 (位置を 5 ms で均すのでクリックにならない)。
- growl: 倍音の重心 (倍音の番号) が位置 0・0.25・0.5・0.75・1 で 1.0・3.4・4.3・6.0・9.6。
- vowel (110 Hz): F1 は A 660 Hz (表 650)・E 440 (400)・I 330 (290)・O 440 (400)・U 330 (350)、F2 は A 1100 (1080)・E 1650 (1700)・I 1870 (1870)。倍音の間隔 110 Hz の中で表に合う。
- sync: いちばん大きい倍音が、比 1・2・4.5・6・8 の所で 1・2・4・6・8 本目。
- clip: 波高率 (ピーク / RMS) が 1.26 → 1.10 → 1.02、3 本目の倍音が基音比 −14.5 → −11.8 → −9.5 dB。
- pwm: 位置 1 (幅 5 %) は 20 本目が谷 (19 本目より 78 dB 低い)。
- basic の saw の位置は、既存の saw と倍音の並びの差が 18 kHz 以下で最大 0.25 dB (基音の音量は −1.4 dB。表はピークを 1 に揃えるため)。

## ベースと主旋律のアナログ風の歪み (2026-12-30)

「リードとベースが細い」への対策の 1 つ。`saturate` (docs/score_format.md) を synthwave・french-house・deep-house で試す (`crates/compose-std/src/compose/sound/saturate.rs`、
各ジャンルの `Hooks::finish` から)。乱数は使わず全曲に掛け、ほかのトラックの音符と設定は変えない。マスターは変えない。

| | 掛け方 | 値 | ジャンル (大きさを戻す `trim`) |
|---|---|---|---|
| ベース | 並列。元の音はそのまま、写しをバス `bass_sat` でチューブ風 (2 次・3 次の倍音) に歪ませ、150 Hz より下を切って足す | drive 12 (fader の後の大きさに対して)、mix 1 | synthwave (0.96)・french-house (0.95)・deep-house (1.04) |
| 主旋律 | EQ の直後にテープ風 (主に 3 次) を混ぜる | drive 6、mix 0.6 | french-house・deep-house (どちらも 1.62) |

deep-house のローリングのベースに前からあった薄い `drive` は外した (歪みを重ねない)。french-house のベースのローパスの開閉は、バスにも同じ動きで掛ける
(閉じた所で倍音だけが漏れないように)。

### 前後 (ソロ、6 曲ずつ、`saturate_report`。大きさを戻した後の値)

「前」は `saturate` を外した音 (deep-house のローリングのベースは、前からあった薄い `drive` も無い音)。

| | 150〜300 Hz | 300 Hz〜1 kHz | 1〜4 kHz | 4〜8 kHz | 100 Hz より下 | 倍音 |
|---|---|---|---|---|---|---|
| ベース synthwave | −0.3〜+0.2 dB | +1.1〜+1.7 | +1.2〜+3.6 | +1.1〜+4.9 | −1.0〜−0.8 | 3 次 +1.6〜+4.3 dB |
| ベース french-house | −0.4〜+0.6 | +0.7〜+2.1 | +1.3〜+3.8 | +2.3〜+4.5 | −1.0〜−0.7 | 3 次 +1.8〜+3.8 |
| ベース deep-house | −0.3〜+0.7 | +1.7〜+2.7 | +2.8〜+4.5 | +1.2〜+5.1 | −0.6〜−0.2 | サブ寄りの曲で 2 次が無音同然から −30〜−24 dB に |
| 主旋律 french-house | −0.7〜+0.3 | −0.1〜+0.3 | −0.4〜0.0 | −0.8〜+0.3 | (元が −45 dB 以下) | 3 次が無音同然から −28〜−22 dB に |
| 主旋律 deep-house | −0.2〜+0.3 | −0.2〜+0.3 | −0.1〜+0.3 | +0.9〜+1.9 | (元が −62 dB 以下) | 3 次が無音同然から −24〜−22 dB に |

- 曲全体: RMS の変化は 0.25 dB 以内、ピークの天井とモノラル化はほぼ同じ、マスターの 4〜22 kHz は最大 +0.2 dB、ドロップの主役 − 伴奏は最大 0.8 dB の変化。
- 主旋律は**倍音が増えて音の縁がはっきりするが、100〜300 Hz の胴は太らない** (歪みは基音より下を足さない)。波高率が 2〜3 dB 下がるので、同じ大きさのまま密に聞こえるはず。
  聞こえ方は数からの推測。胴を太くするなら、下のオクターブの層など別の手が要る。

### 見送ったもの

- **ベースに直に掛ける** (150 Hz より下を分けて残す): 中域の明るい頭を潰すだけで、1〜4 kHz が最大 7 dB 減った。ほぼ基音だけのサブには倍音が出ない。
- **ベースの全帯域に直に掛ける**: 1〜4 kHz が、暗い音の曲では増え、明るい音の曲では減る。波高率が最大 8 dB 下がる。
- **synthwave の主旋律**: 元から倍音が多く、同じ掛け方で増えるのは 4 kHz より上だけ (1.2 dB 前後)。耳に痛い側なので掛けない。

### 資料

- 低音の元の音を残し、ハイパスした写しを歪ませて混ぜる [MusicRadar](https://www.musicradar.com/tuition/tech/how-to-process-bass-using-saturation-609229)、
  並列で歪ませ、音量を揃えて聴き比べる [iZotope](https://www.izotope.com/en/learn/7-tips-for-mixing-bass)、
  低域は歪ませず中域にテープ風 [Sound On Sound](https://www.soundonsound.com/techniques/saturation-strategies-audio-examples)、
  120 Hz より下は残す [Unison](https://unison.audio/multiband-distortion/)。
- **推測**: 150 Hz の境目、drive と mix の値、ジャンルごとの当てはめ (3 ジャンル固有の数値は見つからなかった)。値は上の計測で決めた。
