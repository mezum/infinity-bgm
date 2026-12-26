# 聴感に対応する指標 (暗さ・奇抜さ・不自然さ)

> ジャンルの名前の付け直し (2026-12-14): edm → `bigroom` (Big Room)、house → `pianohouse` (Piano House)、techno → `peaktime` (Peak Time Techno)、trance → `uplifting` (Uplifting Trance)、dubstep → `melodicdubstep` (Melodic Dubstep)、hardstyle → `euphoric` (Euphoric Hardstyle)。旧名の別名は無い。日付つきの調査・記録の本文は書いた時点の旧名のまま (テスト名・ファイル名・コマンド例は新しい名前に直した)。

耳で聴けないので、生成の良し悪しは数値で確かめている。ところが数値だけで「良い」と判断した後に、聴いた人から
「dim を使いすぎているせいか、暗めの印象の曲や奇抜すぎる印象の曲が多い」と言われたことがあった (docs/harmony.md 8 章)。
同じ種類の問題を早く見つけるため、聴感に対応する指標を 1 つの表 (`mood_report`) と回帰テスト (`mood_limits` と既存のテスト) に
まとめた。この文書は、各指標の意味と、過去の感想に対応する指標・テストをまとめる。しきい値はここに書かない (テストのコードと doc コメントを正とする)。

## 1. 実行方法

```sh
cargo test --release -- --ignored mood_report --nocapture             # 全ジャンル × 100 シード
MOOD_SEEDS=300 cargo test --release -- --ignored mood_report --nocapture
cargo test --release mood_limits -- --nocapture                       # 上限の検査 (値も表示する)
cargo test --release -- --ignored build_report --nocapture            # ビルドの進行の型・根音の動き・ドロップへの繋がり (docs/harmony.md 9 章)
cargo test --release build_progressions -- --nocapture                # ビルドの進行の偏りの上限
cargo test --release -- --ignored progression_report --nocapture     # サビの進行の種類・ジャンルをまたいだ重なり・和声リズムの型 (PROG_SEEDS、docs/harmony.md 14 章)
cargo test --release -- --ignored spice_report --nocapture            # dim / sus の場所・前後の和音・メロディ・ベース (SPICE_SEEDS・SPICE_GENRE、docs/harmony.md 10 章)
cargo test --release -- --ignored motion_report --nocapture           # 半音の連続・増 4 度の根音の動き・解決しない非ダイアトニックの長和音
cargo test --release spice_rules -- --nocapture                       # dim / sus の必要条件と量の上限
cargo test --release -- --ignored scale_report --nocapture            # メロディのスケール外の音とそのときのコード (SCALE_SEEDS・SCALE_GENRE、docs/melody.md 6.6)
cargo test --release -- --ignored lead_rhythm_report --nocapture      # 主旋律 (lead) のリズム: リフ・サビ・ドロップの音価・音数・同音・休符・食い (LEAD_SEEDS、docs/melody.md 6.7)
cargo test --release -- --ignored euro_lines_report --nocapture       # ユーロビートのセクション × 主旋律のトラックの打数・音の長さ・和音・分散和音の割合 (EURO_LINES_SEEDS、docs/melody.md 6.15)
```

`mood_report` はシード 1〜`MOOD_SEEDS` (既定 100) をジャンルごとに作曲し (前の曲には合わせない)、最終的な譜面から数える
(描画はしない)。行が指標、列がジャンル。コードは `crates/compose/src/compose/tests/` (`Mood` / `mood` は `common.rs`、`mood_report` は
`reports/mood.rs`、`mood_limits` は `mood.rs`。全体の置き場所は 7 章)、
数え方は `crates/compose-std/src/compose/stats.rs` (`chord_colors`・`sus_places`・`analyze`・`nct`・`clashes`・`climax`)。

## 2. 指標の意味

| 指標 | 数え方 | 聴感 |
|---|---|---|
| 短調の曲 | 最初のキーのスケールの 3 度が短 3 度 (minor / dorian など) の曲の割合 | 暗さ |
| 非ダイアトニック和音の割合 | その時点のキーのスケールに無い音を含むコード / 全コード (`ChordColors::chromatic`) | 奇抜さ |
| dim | 減三和音を含むコード (dim / dim7 / m7b5。スケール上で減三和音になる度数も入る) の数。1 曲あたり / 8 小節あたり | 暗さ・奇抜さ (以前の感想の直接の原因) |
| sus | sus2 / sus4 / 7sus4 の数 | 浮遊感。多いと落ち着かない |
| 借用・変化和音 | 非ダイアトニックのうち、下の 2 つ以外 (bVI・bVII・iv・V+・転調の準備の和音など) | 奇抜さ |
| セカンダリードミナント | 非ダイアトニックのうち、臨時記号の無い V 以外の根音の上の長三和音・属七 (III7 → vi など) | 明るい色付け。多いと落ち着かない |
| 短調の V | 短調系の V の長三和音・属七 (和声的短音階のドミナント)。非ダイアトニックに数えるが普通の和音 | (参考) |
| 場所外の dim / sus | dim は許可した場所 (4 小節ブロックの最後の小節の後半 2 拍で次の根音へ半音で繋ぐ) 以外、sus は「盛り上げる直前・頂点・セクションの末尾・転調の準備」以外 (多くはドロップの直後の sus2) の数 / 曲 | 唐突さ |
| sus が続く最長 | sus のある小節が続く最長の小節数 | 浮遊感が続く |
| 転調 | 1 曲の転調の回数と手法 (`ModMethod`) の分布。型 (上げる転調・一時転調) ごとの割合と行き先は `modulation_kinds_and_rates` (docs/modulation.md) | 奇抜さ (ユーロビート・チップチューンは定番) |
| メロディの半音進行 | 休符を挟まない隣り合う音のうち 1 半音で動く割合 (lead / vox / keys) | 半音が多いと不安定・暗い |
| メロディの増音程 | 同、三全音 (6 半音) と、3 半音でどちらかの音がその時点のスケールに無いもの (増 2 度) の割合 | 不自然・奇抜 |
| メロディの跳躍 | 同、4 度以上 (5 半音以上) / 6 度以上 (8 半音以上) の割合 | 少ないと「なだらか」、多いと乱高下 |
| メロディの 2 度 / 音階の連続 | 同、2 度 (1〜2 半音) の割合と、同じ向きの 2 度が 4 音程以上続く箇所の割合 | 多いと「なだらか」 |
| 浮いた音 | メロディの音のうち、コードトーン・経過音・刺繍音・倚音・掛留などで説明できない音の割合 (`Nct::floating`) | 外れた音 |
| 半音の衝突 | 同時に鳴る持続音 (8 分超) が半音でぶつかり、少なくとも一方がコードトーンでない 16 分の割合 (曲ごとの平均) | 濁り |
| 最後のドロップが最高音 | 最後のサビ相当のメロディの最高音が曲全体で最も高い曲の割合 | 盛り上がりの到達感 |
| 最高音の位置 | ドロップの 8 小節フレーズで最高音が最初に出る位置 (フレーズ内の割合) の平均 | 山の位置 |
| アウフタクト | 1 曲の回数と、セクションの頭以外の 4 小節頭でアウフタクトから始まる割合 | 使いすぎ |
| 曲の長さ | 平均と最短〜最長 | 単調さ |
| 構成の型 | 出た型の種類と、最も多い型の割合 | 単調さ |
| 8 / 16 / 32 小節以外のセクション | その数 (0 であるべき) | 4 / 12 小節で切り替わる違和感 |
| 展開直前のリズム変化 | 4 つ打ちのセクション (次がアウトロ以外) の最後の小節でキックのリズムが変わる割合 | 展開の予告。多すぎるとくどい |

注意:

- 1 曲あたりの数は、同じ素材のセクションが同じ和音になるので、サビの素材に 1 個入れた彩りが曲中で 6〜15 回鳴ることがある
  (例: ハウスの短調でサビ素材の III7 が 15 回)。「どれだけ耳に入るか」を見るため、出現回数で数えている
- 8 小節あたりの値は、曲の長さの違いをならした値 (全曲の合計 × 8 / 全曲の小節数)

## 3. 現在の値

値の表は置かない (曲が変わるたびに古くなる)。`mood_report` (1 章) を流すと、全ジャンルの今の値が出る。

## 4. 感想 → 指標 → テスト

過去の感想 (README と docs に残っているもの) と、それに対応する指標とテスト。新しい感想が来たら、まずこの表の指標で
数値に表れているかを見て、表れていなければ指標を足す。

| 感想 (出典) | 指標 | テスト |
|---|---|---|
| dim を使いすぎで、暗めの印象・奇抜すぎる印象の曲が多い (docs/harmony.md 8 章) | dim の数・場所外の dim・dim の無い曲 | `dim_and_sus_places` |
| 同上 | sus の数・続く長さ・場所外の sus | `dim_and_sus_places`・`mood_limits` |
| 同上 | 非ダイアトニック和音の割合 | `dim_and_sus_places`・`mood_limits` |
| 同上 | 彩りの和音 (借用・変化和音・セカンダリードミナント。短調の V は除く) の 8 小節あたりの数 | `mood_limits` |
| 同上 (暗さ) | 短調の曲の割合 | `mood_limits` |
| 同上 (奇抜さ) | 転調の回数 | `mood_limits` |
| 転調は上に上がるパターン以外に別の調に変わるパターンも欲しい (docs/modulation.md、2026-12) | 型ごとの割合 (上げる転調・一時転調)・一時転調の行き先・転調後の主音の範囲・終わりのキー (`modulation_kinds_and_rates`。改善前は上げる転調 +1 / +2 だけ) | `modulation_kinds_and_rates`・`away_modulation_in_scale_and_end_key` |
| 同上 (濁り) | 半音の衝突 | `harmony_variety_and_clashes` |
| 4 小節や 12 小節で展開が切り替わると、急に変わった感じがする (docs/structure.md 3.5) | 8 / 16 / 32 小節以外のセクション・開始小節 | `sections_on_eight_bar_grid` |
| 同上 | 展開直前のリズム変化 | `rhythm_accents` |
| 繋ぐと 2 曲の間で展開がずれる (docs/structure.md 3.5) | 拍ずれ (デッキの読み出し位置から計算) | `beats_line_up`・`detects_shifted_entry` |
| カットインで大きくテンポが変わると急に感じる。次の曲へ気づかれないほどゆっくり寄せたい (docs/tempo_stretch.md) | 伸縮後の音程・キックの着地のずれ・二重打ち・スペクトル差・負荷 (`stretch_report`)、倍率の推移 | `stretch_keeps_pitch`・`stretch_drifts_toward_next_song`・`cut_approach_meets_halfway`・`beats_line_up_while_stretched`・`stretch_unity_is_bit_exact`・`stretch_unity_mixer_is_bit_exact` |
| アウフタクト使いすぎかも。強拍のところだけ使う程度が良い (docs/melody.md 6.2) | アウフタクトの回数・4 小節頭の割合・1 拍目以外へのもの | `melody_quality` |
| メロディがなだらかな変化が多くて、ちょっと不自然 (docs/melody.md) | 2 度の割合・音階の連続・跳躍 | `melody_quality` |
| 同上 (不自然) | 浮いた音 | `melody_tones_are_explained` |
| 同上 (不自然) | メロディの半音進行・増音程 | `mood_limits` |
| コード進行が dim, sus2/4 ではない時にメロディラインにスケールから外れた音階が選ばれることが少なくとも EDM であった。基本的にスケール通りの音階でメロディを構成し、明確に dim, sus2/4 を使っている時だけその構成音を含めて欲しい (docs/melody.md 6.6、2026-12) | 旋律系のトラック (lead・lead2・keys・vox・pulse2・ハモリ) のスケール外の音の数をコードの種類で分けたもの・転調先のキーで書いた弱起・伴奏のアルペジオのスケール外の音・彩りの和音の上の強拍 / 長い音の半音の衝突 (`scale_report`。改善前 スケール外の音 1.2〜2.6%、曲の 51〜98% (EDM 51 曲)、ほぼ全部が短調の V の導音・セカンダリードミナント・借用和音・転調の準備の構成音。改善後は dim の構成音だけ (100 曲中 0〜3 曲)) | `melody_stays_in_scale` |
| 同上の続き: 伴奏のアルペジオが高い音域でスケール外の構成音を鳴らし、メロディのように聞こえる (docs/melody.md 6.8、2026-12) | `follow: chord` の単音の伴奏のトラック別のスケール外の音 (C4 以上・C5 以上)、Pulse2 の半音の衝突 (`scale_report`。改善前 arp トランス 1927・EDM 1844・ユーロビート 979・チップチューン 2304、pizz 79、Pulse2 339。改善後は dim の構成音だけ (0〜11)、Pulse2 0) | `melody_stays_in_scale` |
| euro beat のリフや主旋律の音があまり目立っていないので、もう少しアタックが強めになる様にして欲しい。主旋律もリフの様に刻んで欲しい (docs/melody.md 6.7、2026-12。アタックは音色側) | ユーロビートのサビの主旋律の音価の分布・1 小節の音数・2 拍以上の音の位置・同音の連続・休符・シンコペーション・発音位置 (`lead_rhythm_report`。改善前 8 分以下 51%・1 小節 5.0 音・2 拍以上の音の 54% がフレーズの途中、改善後 91%・7.4 音・0%) | `eurobeat_chorus_chops`・`eurobeat_shape` |
| euro-beat の主旋律はリフと同じ様な 16 分に刻みつつ元々長音にしていた部分を同じ音程で連打で鳴らすのが良いかも。音ももう少しアタック強めのリリース短めにするとより良いかも (docs/melody.md 6.12、docs/sound_design.md「ユーロビートのリード」、2026-12) | サビの鳴っている粒の音価・1 小節の打数・隣どうしが同じ高さの対・休符 (`lead_rhythm_report`、粒で数える。前 16 分 0.18・7.4 音・同じ高さ 0.19・休符 0.04、後 0.99・14.5 打・0.59・0.09)。リードの頭 − 胴・立ち上がり・16 分のリフの RMS (`euro_attack_report`。前 3.2〜3.7 dB、後 4.3〜5.2 dB) | `eurobeat_chorus_chops`・`eurobeat_shape`・`euro_sabi_vs_riff` |
| euro-beat はインスト系を想定しているので、ボーカルに対応するリードも 16 分で刻んで欲しい。それぞれのリードも下支えする低音を足した和音を利用して厚みを出したい (docs/melody.md 6.15、2026-12) | セクション × 主旋律のトラックの打数/小節・音の長さの分布・和音の打の割合 (`euro_lines_report`。A メロ 5.8 → 12.8 打・16 分 0.11 → 0.98、B メロ 1.8 → 11.2 打、和音の打 vox 0 → 0.94〜1.00・サビ 0.09 → 0.89・リフ 0 → 0.40)。曲の RMS・peak・<120 / 120–500 / 2k–8k / >8k・モノラル化 (`euro_loudness`。差は 0.16 dB 以内) | `eurobeat_underpin` |
| euro-beat のリードは下支えの音に加えてアルペジオ化しても良いかもしれない (docs/melody.md 6.15 の追記、2026-12) | 分散和音の出る曲の割合・セクションごとの分散和音の打の割合・伴奏の arp と同時に鳴る打と音域の差 (`euro_lines_report`、`EURO_LINES_SEEDS=40`。16 / 40 曲、arp と 1 オクターブ以内 7%)。曲の RMS・peak・帯域・モノラル化 (`euro_loudness`。差 0.19 dB 以内) | `eurobeat_spread` |
| euro-beat とかのために orchestra hit 音源が欲しいかも (docs/sound_design.md「オーケストラヒット」、2026-12) | 1 発の帯域 (<120 / 120–500 / 500–2k / 2k–8k / >8k)・重心・4 kHz / 8 kHz より上・立ち上がり・−20 dB までの時間 (`orch_hit_report`。旧 <120 −21〜−31 dB・>4k −11〜−14 dB・−20 dB まで 150〜175 ms、新 −12〜−17・−15〜−19・130〜165 ms)、使いどころごとの数 | `orch_hit_sound` |
| euro-beat など、オケヒが入っても問題ないジャンルで展開直前の 0.5 〜 1 小節の間に 8 分 4 回とか付点リズムで鳴らす合いの手オケヒ (docs/sound_design.md「展開の直前の合いの手」、2026-12) | 合いの手のある曲の割合・1 曲のか所数・形・変わり目の種類・ロール / フィル / 吸い込み系の FX / ギャップ / チャイム / キメ / 既存のオケヒと同じ小節の数 (`orch_fill_places --nocapture`。前は 0、後 20 曲でユーロビート 19・EDM 16・トランス 16・ニューディスコ 17 曲、1 曲 2.9〜3.1 か所)。曲の RMS・peak、合いの手の小節の帯域・>4k・3〜8 kHz の山・モノラル化の前後 (`orch_fill_report`。500 Hz〜2 kHz だけ +0.1〜+0.5 dB、他は ±0.1 dB) | `orch_fill_places`・`orch_hit_sound` |
| メインメロディは盛り上がるところは数音だけ和音にできると良いかも (docs/melody.md 6.5) | ハモリの数・位置 (セクション)・音程の分布・3 和音の割合 (`harmony_notes_report`。1 曲 6 箇所前後、最後のドロップが最も多い) | `lead_harmony` |
| (盛り上がり) | 最後のドロップが最高音 | `climax_alignment` |
| build の前にメロディがあったら少しずつロールしていく様にメロディを build においた方が良い。急にメロディがなくなるから盛り下がる (docs/melody.md 6.9、2026-12) | ロールのあるビルドの数・直前の主旋律との対応・ロールの音のコードトーン率・発音間隔の詰まり方・強さの変化 (`build_roll --nocapture`。改善前 0、改善後 ハウス 20 / 42・トランス 39 / 39・EDM 44 / 44 ビルド) | `build_roll`・`lead_stands_out` |
| 曲展開のロールの 32 分は最後の 2 拍だけにしたい。代わりに、余った分だけ 8 分の区間を増やしたい (docs/melody.md 6.9、2026-12) | ロールの段の長さ (前 32 分 3 拍・8 分 1 小節、後 32 分 2 拍・8 分 1 小節と 1 拍) | `build_roll` |
| メロディを和音にする時、後続の 1, 2 拍分は和音にしたままの方が良さそう。ルート音は維持するパターンも (docs/melody.md 6.10、2026-12) | 後続の音まで和音が続く箇所の割合・伸ばしたハモリの上で主旋律が動く箇所の割合・1 箇所の長さ (`harmony_holds --nocapture`。改善前 0 / 0、改善後 0.50 / 0.10・平均 2.1 拍) | `harmony_holds`・`lead_harmony` |
| ラストのサビは主旋律をほぼ全て和音にする展開も候補に追加して良いかも (docs/melody.md 6.13、2026-12) | 丸ごと和音のセクションの出現率・8 分以上の主旋律の音のうち和音の割合・最後のドロップの崩しとの重なり (`last_drop_full_harmony --nocapture`。27%、0.95、13 曲)・最後のサビの主役 − 伴奏 (ユーロビート +3.8 / +7.2 dB) | `last_drop_full_harmony`・`lead_harmony` |
| 主旋律の和音化の範囲だけれども、これまでの条件に加えて対象の音から遡って一番直近の拍から次の拍直前までも和音にした方が良さそう (docs/melody.md 6.14、2026-12) | 和音の音の割合・箇所の長さの分布・箇所の頭と終わりが拍に揃う割合 (`harmony_beat_aligned --nocapture`。8 ジャンル × 5 シードで 頭 0.966 → 0.975・終わり 0.771 → 0.982) | `harmony_beat_aligned`・`harmony_holds` |
| 長い曲は最後のサビだけ部分的にテーマを崩して高い音にいく確率をあげて良い (docs/melody.md 6.11、2026-12) | 長い曲 (3:45 以上・ドロップ相当 2 回以上) のうち崩した曲の割合・最後のドロップが最高音 (`last_drop_climbs --nocapture`・`mood_report`。改善前 ユーロビート 31%・チップチューン 93%、改善後 40%・94%) | `last_drop_climbs` |
| 長く流すとテンポが 143〜146 BPM に寄って単調 (以前) → 各ジャンルは典型的なテンポで (要望、2026-12) | ジャンルごとのテンポの範囲と散らばり・ジャンルの比率・重ねる組のテンポ差・種類の分布 | `tempo_follows_genre`・`disjoint_genres_never_overlap_across` |
| カットイン系ではキーも大きく変えてよい (要望) | 重ねない繋ぎの前の曲とのキーの差・余韻との半音の衝突 | `keys_spread_with_cut_transitions`・`tail_link_avoids_semitone_clash` |
| setup のベースラインは続きの区間で流れるベースラインへの繋がりを予期させるために、ベースの音程を 2 種類使う様にした方が良いかも (docs/structure.md 3.11、2026-12) | セットアップのベースの音の種類・2 つ目の音が続く区間に出てくるか (`setup_percussion_and_bass --nocapture`。前 0 曲、後 420 / 420 曲)・前の曲との半音の組 (`setup_mix_clash_report`・`dj_pairs_report`。前後でほぼ同じ) | `setup_percussion_and_bass`・`tail_link_avoids_semitone_clash` |
| intro の前にある setup (曲の先頭 8 小節) のベースは intro のコード進行を踏襲した方が繋ぐときに程よく変わった感が出そう (docs/structure.md 3.15、2026-12) | セットアップの小節ごとの根音と続くセクションの同じ小節目の根音・ベースの音の種類 (`setup_percussion_and_bass --nocapture`)、境目の繋がり (`setup_bass_leads_into_next --nocapture`)、前の曲との半音の組 (`setup_mix_clash_report`。重ねる区分の 8 小節の繋ぎ 前半 0.38 → 0.40・後半 0.43 → 0.43 組/小節) | `setup_percussion_and_bass`・`setup_bass_leads_into_next` |
| (特に EDM の) ビルドのコード進行が似たような上昇系に偏っている (docs/harmony.md 9 章) | ビルドの進行の型の分布・根音の動き (2 度上行が半分以上 = rising)・根音の列の種類・ドロップの頭への繋がり (`build_report`。改善前 rising 57〜86%、改善後 24〜40%) | `build_progressions` |
| コード進行自体もジャンルを超えてパターンがほぼ同じなので、パターンを増やしたい (docs/harmony.md 14 章、2026-12) | 最初のドロップの頭 8 小節の和音・根音の骨格・頭 4 小節の骨格の種類と他ジャンルとの共有、和声リズムの型の分布 (`progression_report`。頭 4 小節の骨格を他ジャンルと共有する曲 74% → 46%、和音 8 小節の種類 182 → 377)、直近 5 曲に同じ進行 (`sameness_report`) | `harmony_variety_and_clashes`・`spice_rules`・`inversions_smooth_the_bass`・`mood_limits`・`melody_quality`・`harmony_holds` |
| dim、sus2/4 の使うタイミングを減らした方が良い。特に euro-beat で不自然な移動の仕方を感じた。スパイスなので入れすぎると曲を変質させる (docs/harmony.md 10 章) | dim / sus のある曲の割合・1 曲あたりの数・どちらも無い曲・未解決の sus・メロディの 3 度とぶつかる sus・前後が半音で繋がらない dim (`spice_report`。改善前 eurobeat dim 45%・sus 82%・どちらも無い 12%、跳躍で入る dim 31/34、改善後 dim 3%・sus 35%・どちらも無い 65%) | `spice_rules`・`dim_and_sus_places`・`mood_limits` |
| 1 拍だけボリュームを絞るパターンは 1 拍丸ごと無音だと事故った様に聞こえる。リバーブで残響を作り、無音を抜ける直前にアウフタクトで最大 1 拍分フィルした方が良い (docs/structure.md 3.7、2026-12) | ギャップの直前の 1 拍・余韻・同じ区間の直接音 (リバーブ・ディレイを外した描画)・最後の 16 分の直接音・ドロップの 2 拍目に残る尾 (`gap_keeps_tail_and_fills --nocapture`。改善前はマスター音量で全部 0) | `gap_keeps_tail_and_fills` |
| 1 小節の無音演出はちょっと長いかも。1, 2 拍までに限定した方が良いかも。half time の drop は 8 小節くらいが良いかも、16 小節はちょっと長く感じた (docs/structure.md 3.8、2026-12) | ギャップのある曲・ギャップの長さの分布・ドロップのキックのハーフタイムの最長の連続 (`form_report`。改善前 4 拍のギャップ 6 ジャンルで 64 回・ハーフタイム 16 小節 54 回、改善後 0) | `gaps_and_half_time_are_short` |
| EDM の build から drop にいく時、fake でなければ half にしない方が盛り上がる。EDM 以外でも本物の drop に繋げるなら half time を無くしたい (docs/structure.md 3.10、2026-12) | ドロップのキックのハーフタイムのある曲 (`form_report`。前 house 13%・deep house 23%・techno 28%・trance 23%・EDM 45%、後はフェイクドロップの分だけ 5% / 7% / 12% / 7% / 23%) | `gaps_and_half_time_are_short` |
| ウインドチャームはもう少しなだらかに鳴らしたい。残響音もあるともっと良い。ベル系の高音が耳に痛い (docs/sound_design.md「ウインドチャイムのなだらかさと残響」、2026-12) | 曲の中のチャイム 1 回の粒の頭・最初 / 最後の粒の大きさ・最大の -6 dB までの拍・終わりから -20 / -60 dB・残響の寄与・次のセクションの頭・4 kHz 以上と 3〜8 kHz の割合 (`wind_chime_is_smooth --nocapture`。改善前 粒の頭 0〜1 ms・最初の粒 -0.2〜-4.0 dB・4 kHz 以上 -1.8〜-6.4 dB、改善後 7〜8 ms・-15.5〜-24.5 dB・-4.2〜-13.2 dB) | `wind_chime_is_smooth` |
| ウインドチャームは 0.5 拍以内に鳴らし始めて残響音を 1 小節分ほど響かせる方が良さそう (docs/sound_design.md「ウインドチャイムの鳴り始めと残響の長さ」、2026-12) | 曲の中のチャイム 1 回の 10 ms ごとの包絡: 鳴り始めから最大の -6 dB までの拍・最大の位置・粒の終わりから -20 / -40 dB までの小節 (`wind_chime_is_smooth --nocapture`。改善前 -6 dB まで 0.95〜3.34 拍・-40 dB まで 0.54〜1.33 小節 (粒を 4〜8 拍に広げていた)、改善後 0.25〜0.36 拍・0.97〜1.35 小節) | `wind_chime_is_smooth` |
| リバースシンバル、前半もう少し小さくして中盤はもう少しなだらかに大きく鳴って欲しいかも (docs/sound_design.md「リバースシンバルの膨らみの形」、2026-12) | 2 拍・1 小節・2 小節・4 小節のリバースクラッシュ (`swell` = `REV_SWELL`) の全長を 10 等分した各点の大きさ (最大との差 dB) (`reverse_ends_on_bar --nocapture`。改善前 (swell 1.5) 30% の点 -17.7〜-19.6 dB・50% -9.7〜-12.1 dB、改善後 (swell 3) -33.7〜-35.4 dB・-18.9〜-21.1 dB) | `reverse_ends_on_bar` |
| 転調は直前の展開が終わる最後の 1, 2 小節で予感をコードやスネアロールで演出した方が良い。今は中途半端な位置で転調している (docs/harmony.md 7.5、2026-12) | 転調の位置 (セクションの頭 / 途中)・直前のセクション・直前 2 小節の新しいキーの V・最後の小節のスネアのロール / フィル・吸い込み・キックの抜き (`modulation_report`。改善前 ダンス系 33 / 91 曲がドロップの途中、9 曲がダブルドロップの 2 つ目、チップは主題 A の 2 回目) | `modulation_at_section_head_with_herald`・`modulation_is_foreshadowed` |
| 転調の予感を出すコード進行とブレイク (ギャップ) でベースを一時停止させる演出が被ると、転調を予告するベース音が無くなって転調が唐突になる。転調時はブレイクしない (docs/harmony.md 7.6、2026-12) | 転調の直前の小節のギャップ・最後の拍でベース (bass / sub / tri) の音符が鳴っていない曲と経路・`four_stop` の小節のベースの 4 拍目と 1〜3 拍目の差 (`modulation_bass_report`。改善前 ギャップ ハウス 8/19・トランス 12/30・EDM 11/25・チップ 5/100、ベースが止まる曲 ダンス系 70/74 (ギャップ・ビルドの後半・落ちサビ)・ユーロビート 100/100 (キメの全休止)、改善後 0) | `modulation_keeps_bass_to_the_end`・`gap_keeps_tail_and_fills`・`modulation_at_section_head_with_herald`・`modulation_is_foreshadowed` |
| 分数コード指定できた方が良さそう。転回形コードを使った方が収まりがいい和音がありそう (docs/harmony.md 12 章) | ベース音の隣どうしの音程の分布・4 度超の跳躍の割合・転回形で順次にできる跳躍・分数コードの数と種類と文脈・ベースの音域 (`bass_report`・`inversion_contexts`・`bass_range_report`。4 度超の跳躍 前 26〜38% → 分数コード 26〜37% → ルート位置も直前に寄せて 10〜11% (12.6)、転回形 1 曲 0.3〜4.9 個 (ルート位置を寄せた後)) | `inversions_smooth_the_bass`・`lead_harmony`・`bass_pattern_distribution` |
| やっぱり分数和音を使える様にして欲しい。House のエレクトロピアノとかで分数和音がないために急に上げ下げが起きて不自然 (docs/harmony.md 13 章、2026-12) | 和音のパートの変わり目のトップノートの跳躍 (平均・p90・最大・5 半音超)・各声部の移動量・最低音 (`voicing_report`。前 平均 4.9〜6.3・最大 10〜15、後 平均 1.1〜2.6 (eurobeat の pno 3.7)・最大 3〜8)、曲の RMS・peak・低域 (`voicing_loudness`) | `chord_parts_move_smoothly` |
| ベースの音間隔を 4 分音符のみだけのパターン以外が欲しい (例えば裏拍 16 分 2 個の繰り返しとか) (docs/structure.md 3.12、2026-12) | ベースの型の分布と、小節内の発音の間隔がすべて 1 拍の小節の割合をセクションの種類ごとに (`bass_pattern_distribution --nocapture`。ダンス系の全体 前 28〜38% → 後 14〜27%、イントロ 100% → 19〜33%) | `bass_pattern_distribution` |
| パンをもう少し大袈裟に左右に振って音空間を広く使って欲しい (docs/sound_design.md「ステレオの広がり」) | Side / Mid のエネルギー比・帯域別の L/R 相関・L/R の RMS の差 (曲全体・セクション)・モノラル化の RMS の低下・1 拍ごとの L/R の動き (`stereo_report`。改善前 S/M ダンス系 -8.3〜-11.2 dB・チップ -26.0 dB、改善後 -6.8〜-8.1 dB・-22.0 dB) | `stereo_width_and_mono` |
| Euro Beat はもうちょっと厚みのあるリードや主旋律にしたい (docs/sound_design.md「ユーロビートのリード」) | リードの厚みの指標 (`lead_feats`: 200 Hz〜1 kHz の胴・2〜8 kHz の輝きのエネルギー比、全音符の持続部の倍音の密度 (最大 -40 dB 以上の帯域幅)、L/R 相関・モノラル化、立ち上がり)、曲中のサビでの lead と全体の RMS の差 (`euro_lead_report`。改善前 (euro_hyper_saw、チェーン込み) 胴 -5.4 dB・相関 0.60・サビの lead − 全体 平均 -10.6 dB、改善後 (euro_thick_lead) -3.2 dB・0.70・-10.1 dB) | `euro_thick_lead`・`eurobeat_shape` |
| House の音源がちょっと House っぽくないかも。どんなパラメータの音源が使われているか調査してそれっぽさを高めたい (docs/sound_design.md「ジャンル別の音源の現状と調整」) | トラック × 音源ごとの曲数と単体の特徴量 (帯域・重心・アタック・-20 / -40 dB までの長さ・キックの基音の落ち方)、16 分の裏の位置 (スウィング)、曲全体とドロップの帯域 (`genre_sound_report`。ハウスの改善前: スウィング 50 %・ベースの 17/25 が鋸歯状波・ハットの重心 11.6 kHz・シェイカーの -20 dB まで 28 ms、改善後: 56.4 %・鋸歯状波 5/25 (FM 12・オルガン 5)・9.7 kHz・89 ms) | `pianohouse_sound`・`uplifting_sound`・`bigroom_sound`・`chiptune_sound`・`eurobeat_backing_sound` |
| 各トラックの音量を調整して欲しい。メインとなる音が聞き取りやすくなる様に (docs/sound_design.md「主役の聞き取りやすさ」) | セクションごとの主役 (lead → keys → vox → … の順で半分以上の小節に音があるもの) と伴奏の K 特性のエネルギー差・帯域ごとの主役 − それ以外・1k–5k で負ける割合・トラックごとの主役との差・主役の S/M・リードのサイドチェイン / wet・マスターの落ち (`balance_report`。改善前: トランスのドロップ −1.8 dB・負ける割合 0.93、ユーロビートのサビ −1.5 dB、ハウスのビルド (vox) −6.2 dB でパッドが +6.1 dB 上、改善後 +4.3 / +3.7 / +5.0 dB) | `lead_stands_out` |
| euro beat のリフや主旋律の音があまり目立っていないので、もう少しアタックが強めになる様にして欲しい (docs/sound_design.md「主役の聞き取りやすさ」) | 16 分のリフ (145 BPM) の各音の頭 0〜25 ms と 25〜80 ms の RMS の差・立ち上がり (頭 40 ms の最大の −3 dB まで)・RMS、キックのサイドチェインあり / なし (`euro_attack_report`。改善前 頭 − 胴 1.0〜1.8 dB・立ち上がり 0.9〜3.8 ms、改善後 3.2〜3.7 dB・0.9〜1.1 ms) | `euro_sabi_vs_riff` |
| 配信中にベル系の高音が耳痛かったと意見があり、自分もそう思ったので、今の音にローパスかけた方が良いかも (docs/sound_design.md「ベル系の高音」) | ベル系・金属系の候補のトラックの曲中の 4 kHz / 8 kHz より上のエネルギー比・3.2〜8 kHz の 1/3 オクターブ帯の山・音域・lead との音量と >4 kHz の量の差 (`bell_report`。改善前 fm_bell >4k −0.8〜−3.5 dB・山 −1.5〜+8.0 dB、改善後 −7.7〜−10.8 dB・山 −0.6〜−2.3 dB。目安のリードは −7〜−12 dB)、曲全体の RMS・peak (`bell_loudness`) | `bell_highs` |
| 全体的に高音域が必要以上に抑えられていてエッジの聞いた音がなくなっている。マスターのイコライザはブースト入れない様にしたい。余分な波形が出ない様に 20Hz 未満と 20kHz 以上はカットオフしたい (docs/sound_design.md「高域の戻し」) | マスターの帯域ごとのエネルギー比 (<20〜>22k の 9 帯) と 1 オクターブ帯の傾き (`master_spectrum_report`。マスターの EQ のブースト無しで 4〜22 kHz は前と ±0.2 dB、>22k −20〜−26 → −30〜−38 dB)、トラックごとの >4k / >8k の内訳 (`master_highs_by_track`。トランスの lead +1.1 / +2.2 dB、暗いジャンルのオープンハット +1.6〜+2.3 dB)、帯域制限の周波数特性 | `master_highs`・`master_eq_no_boost`・`band_limit_response` |
| 同じジャンルの曲が同じ音色に聞こえる。音源とエフェクトの値を曲ごとに揺らす (docs/sound_design.md「曲ごとの音色の揺らぎ」) | 10 曲の中で違う値の組の数 (`variety_report`。多くのトラックで 1〜3 → 9〜10 通り)、音色の特徴量の曲間の距離 (`timbre_spread_report`)、8 ジャンル × 10 曲の RMS・peak・帯域 | `timbre_varies_per_seed`・`lead_stands_out`・`stereo_width_and_mono` |
| euro-beat の主旋律がアタック弱くてかつリフとほぼ同じで聞き取りづらい。リフよりもより厚い音にしたい (docs/sound_design.md「ユーロビートのサビの主旋律」) | リフ (riff) とサビ (lead + lead_wide) の倍音の密度・胴・輝き・左右の相関、16 分のリフでの頭 − 胴と立ち上がり、曲中の区間での曲との差 (K 特性)・帯域・Side − Mid、曲の RMS・peak (`euro_sabi_report`) | `euro_sabi_vs_riff` |
| 主旋律の音源がずっと一緒だと耳が疲れてしまうので、サビ以外のところで一時的に変えておく展開も用意すると良いかも (docs/sound_design.md「主旋律の一時的な音色替え」) | 1 曲の中で主旋律が使う音色の数と同じ音色が続く最長の時間 (`lead_timbre_report`)、替えた音色と lead のソロの RMS の差 (`lead_alt_report`) | `lead_alt_switch` |
| 今の音源数だと似たパターンが多くて曲のバリエーションが広くないから、組み合わせ爆発を意図的に起こしてマンネリ感を消したい (主旋律の音色。docs/sound_design.md「主旋律の層」) | 主旋律の音色 (lead + 層) の種類と直近 5 曲に同じ主旋律の音色がある割合 (`sameness_report`)、全組み合わせのソロの RMS・層の大きさ・帯域・モノラル化 (`lead_layers_report`)、曲の RMS・peak (`song_levels_report`) | `lead_layers_sane` |
| 同上 (主旋律以外の上物の音色。docs/sound_design.md「上物の音色の候補」) | 上物の音色の組の種類・最頻の組の曲数・役割ごとのエントロピー (`sameness_report`。synthwave 20 / 12 → 100 / 1、nu-disco 3 / 36 → 100 / 1 など)、型ごとの元の音との RMS・重心・アタック・減衰・広がり (`upper_shape_report`)、10 ジャンル × 5 曲の RMS・peak・120–500 Hz・モノラル化 (`uppers_mix_report`) | `upper_shapes_sane`・`new_presets_level_matched`・`lead_stands_out`・`master_highs`・`stereo_width_and_mono` |
| キックの音が重低音を抑えて低音〜中音域のアタックを追加した方がキレが上がるかも (docs/sound_design.md「キックのキレ」) | キック 1 発の帯域 (<60 / 60–120 / 120–500 / 500–2k / >2k)・ピークまでの時間・最初の 10 / 30 ms の割合・30 ms の 100 Hz〜2 kHz・120 Hz 未満の余韻 (-20 dB まで)・基音の下がり方・クレスト・DJ の低域カットで残る量、曲中のドロップ 8 小節のキック、曲全体の RMS / peak・120 Hz 未満・モノラル化・4〜22 kHz (`kick_report`)、ポンピング (`pump_report`) | `kick_punch`・`bigroom_sound` |
| 組み合わせ爆発を意図的に起こしてマンネリ感を消したい: ドラムの部品の変種 (docs/sound_design.md「ドラムの部品の変種」) | 部品ごと・変種ごとの 1 発の RMS / peak の差・重心・余韻 (`drum_var_report`)、100 曲のドラムの音色の組の数と直近 5 曲に同じ組の割合 (`sameness_report`)、変種を固定したポンピング (`PUMP_KICK_VAR=0〜2 pump_report`) | `drum_var_combos`・`kick_punch` |
| 組み合わせ爆発を意図的に起こしてマンネリ感を消したい: ドラムの刻みの変種 (docs/sound_design.md「ドラムの刻みの変種」) | 直近 5 曲に同じドラムの型 (最初のドロップの頭 4 小節の打楽器の音の頭) がある割合 (`sameness_report`) | `drum_grooves_keep_type`・`four_bar_grid`・`setup_percussion_and_bass`・`break_build_kick_fade` |
| 組み合わせ爆発を意図的に起こしてマンネリ感を消したい: エフェクトのチェーンの型 (docs/sound_design.md「エフェクトのチェーンの型」) | チェーンの組の種類・最頻の組の曲数・役割ごとのエントロピー (`sameness_report`。指紋は段の並び + 型の名前。組 synthwave 38 → 100・nu-disco 25 → 100・deep-house 14 → 100 など)、ジャンル × トラックのチェーンの種類と最頻の並び (`chain_report`)、10 ジャンル × 5 曲の RMS・peak・120–500 Hz・モノラル化 (`uppers_mix_report` の前後) | `chain_types_sane`・`lead_stands_out`・`lead_layers_sane`・`lead_alt_switch`・`gap_keeps_tail_and_fills`・`stereo_width_and_mono`・`master_highs`・`sound_chains` |
| build の時のスネアロール時に、急にベース音がなくなって違和感があるので、直前にベースがあれば、細かくしないでそのまま続けていて欲しい (docs/structure.md 3.14、2026-12) | 直前にベースのあるビルド・無いビルドの数 (`build_keeps_bass --nocapture`。10 ジャンル × 12 曲で 131 / 76) | `build_keeps_bass` |
| dubstep のワブルベースをもっとうねりを強めにしたい。まだベースが主役になりきれていない。ベースだけで盛り上げる場面が欲しい (docs/sound_design.md「ダブステップ」の「ベースを主役に」、2026-12) | ドロップの区間のベースのエネルギーの割合・帯域別の割合・ミッドベースの重心の揺れ (`melodicdubstep_bass_report`。500 Hz〜2 kHz のベースの割合 13〜29 % → 39〜57 %、重心の標準偏差 0.63〜0.88 → 0.72〜1.07 oct) | `melodicdubstep_bass_lead`・`melodicdubstep_sound`・`melodicdubstep_shape`・`melodicdubstep_loudness` |
| Big Room などを聴いてみたが、主題の音の動き方が同じものが多い (docs/melody.md 6.20、2026-12) | 同じジャンルの別の曲どうしでモチーフの音程・向きの列、4 小節ごとの向き (上昇・下降・山・谷・平坦) の並び、主題の向きが一致する確率・種類・最頻の占有、跳躍の後の反対向きの 2 度・2 度の後の同じ向きの 2 度・フレーズ末の 2 度の下降・シーケンスの割合 (`theme_motion_report`。bigroom の 4 小節の平坦 74 → 36%、4 小節 × 4 の並びの一致 24.9 → 2.2%)。14 ジャンル × seed 1〜3 の RMS・peak・モノラル化と同じ seed の譜面の一致 (`motion_loudness`) | `melody_quality`・`climax_alignment`・`lead_harmony`・`mood_levels_keep_limits` |
| 経過音はコードに縛られない形にしたい (docs/melody.md 6.21、2026-12) | 主題の順次・跳躍の後の反対向きの 2 度・2 度の後の同じ向きの 2 度・非和声音のうち前後とも 2 度 / 片側だけ / 繋がらない・強拍のコードトーン (`theme_motion_report`。順次 26〜49 → 31〜66%、跳躍の後の反対向きの 2 度 13〜30 → 19〜48%) | `passing_tones_free`・`melody_quality`・`melody_tones_are_explained`・`mood_levels_keep_limits` |

`mood_limits` は 5 ジャンル × 12 シード (短調の割合だけ計画のみで 200 シード)。上限は現在の値に
余裕を持たせたもの (おおむね 1.3〜2 倍)。上限を超えたら、まず `mood_report` で全体の値を見て、意図した変更なら上限と
この文書を更新する。

## テンポとジャンル (2026-12)

`cargo test --release -- --ignored --nocapture tempo_report` (シード 11、300 曲。曲数は `TEMPO_SONGS`)。テンポの範囲と出典は
[genres.md](genres.md) の「生成テンポ」、区分 → ジャンル → テンポの決め方は [dj_engine.md](dj_engine.md) の「トランジション」。

同じジャンルは続く 7 曲のうち 2 曲まで (`compose::GENRE_SPAN`・`GENRE_CAP`、`next_genre`。要望 2026-12)。重ねる繋ぎで近いテンポの
ジャンルが全部上限なら離れたジャンルから選ぶ (伸縮で届けば重ね、届かなければ重ねない種類。300 曲で重ねる組の 3% 以下)。
有効なジャンルが 3 つ以下で守れないときは上限を外す。検査は `genre_cap_in_recent_songs`。

全ジャンル・自動: ジャンルごとのテンポ (1 BPM ごとの曲数、範囲の下端から)

| ジャンル | 曲数 | 平均 | 分布 |
|---|---|---|---|
| house 120〜128 | 52 | 124.7 | 0, 2, 6, 7, 10, 11, 4, 4, 8 |
| EDM 126〜132 | 59 | 129.3 | 2, 8, 7, 12, 17, 8, 5 |
| trance 134〜142 | 64 | 137.9 | 2, 3, 8, 11, 15, 13, 10, 2, 0 |
| chiptune 140〜160 | 68 | 149.8 | 4, 2, 1, 2, 1, 7, 1, 3, 2, 8, 3, 8, 7, 4, 2, 5, 1, 2, 2, 3, 0 |
| euro-beat 150〜160 | 57 | 154.3 | 3, 9, 3, 2, 6, 16, 10, 6, 1, 1, 0 |

ジャンルの比率と続く長さ (同じジャンルが k 曲続いた回数、k = 1〜8 以上)

| 選んだジャンル・繋ぎ | 比率 (house / trance / EDM / euro / chip %) | 平均 / 最大 | k = 1, 2, 3, … |
|---|---|---|---|
| 全ジャンル・自動 | 17.3 / 21.3 / 19.7 / 19.0 / 22.7 | 1.74 / 5 | 91, 49, 20, 9, 3, 0, 0, 0 |
| 全ジャンル・自動 (直近の出現数で戻す前) | 15.0 / 24.7 / 21.0 / 14.0 / 25.3 | 1.90 / 8 | 87, 34, 18, 9, 7, 2, 0, 1 |
| 全ジャンル・`long_mix` 固定 | 0 / 9.3 / 0 / 39.7 / 51.0 | 4.41 / 11 | 8, 16, 7, 5, 7, 10, 7, 8 |
| 全ジャンル・`cut` 固定 | 17.3 / 21.7 / 18.7 / 22.0 / 20.3 | 1.20 / 4 | 206, 36, 6, 1, 0, 0, 0, 0 |
| house + EDM | 49.3 / — / 50.7 / — / — | 1.92 / 7 | 81, 38, 18, 11, 5, 1, 2, 0 |
| house + euro-beat | 47.7 / — / — / 52.3 / — | 3.26 / 11 | 22, 21, 17, 10, 8, 5, 3, 6 |
| house のみ | 100 | — | — |

繋ぎの種類 (cut / long_mix / filter_sweep / echo_out / reverb_out / scratch / roll の回数)

| 選んだジャンル | 全体 | 同じジャンルの組 | 別ジャンル (テンポ域が近い) | 別ジャンル (テンポ域が遠い) |
|---|---|---|---|---|
| 全ジャンル・自動 | 24, 67, 61, 31, 44, 42, 30 | 3, 52, 49, 6, 5, 6, 7 | 6, 15, 12, 7, 6, 10, 3 | 15, 0, 0, 18, 33, 26, 20 |
| house のみ | 24, 68, 60, 39, 36, 42, 30 | (全体と同じ) | — | — |
| house + EDM | 24, 66, 62, 39, 36, 42, 30 | 12, 34, 30, 17, 18, 19, 14 | 11, 32, 32, 21, 16, 20, 14 | 1, 0, 0, 1, 2, 3, 2 |
| house + euro-beat | 24, 67, 61, 32, 43, 42, 30 | 11, 67, 61, 17, 19, 15, 18 | — | 13, 0, 0, 15, 24, 27, 12 |

「テンポ域が近い」は前の曲のテンポ ±3 BPM が次のジャンルの範囲にかかる組。テンポ域が遠い組で echo_out より reverb_out が
多いのは、テンポ差が ±8% を超えると echo_out の重みを下げるため。

重ねる組のテンポ差 (0 / 1 / 2 / 3 / 4 以上 BPM): 全ジャンル・自動 34 / 72 / 20 / 2 / 0、`long_mix` 固定 89 / 151 / 56 / 3 / 0、
house のみ 32 / 76 / 20 / 0 / 0、house + EDM 23 / 70 / 28 / 7 / 0、house + euro-beat 41 / 70 / 17 / 0 / 0。
重ねない組の最大差は 36 BPM (house ↔ euro-beat / chiptune)。

- ジャンルの比率: 重ねるときの重みは対称 (二重確率行列) を狙ったが、テンポ域の幅と重なり方が違う (chiptune は 20 BPM 幅で
  trance・euro-beat の両方に掛かる) ので中央・広い域に寄った。直近 10 曲の出現数で重みを割ると 17〜23% に戻る
- `long_mix` 固定: 重ねる繋ぎしか無いので、テンポの近いジャンルへ少しずつしか移れない。シード 11 では trance → chiptune →
  euro-beat の側に留まり、house・EDM が 0 曲だった (trance の下端 134 から EDM へ移るには 135 BPM 以下の trance が要るが、
  テンポは範囲の中央へ寄る)。固定は「必ず重ねる」意味なので、ジャンルの偏りは受け入れている

## 5. 残っていること

- 指標はどれも数値の目安で、聴感との対応は過去の感想 (3 件) から推した仮説。例えば「セカンダリードミナントが 8 小節あたり
  0.3〜0.4 回」が多いか少ないかは聴いて判断していない
- メロディの増音程は「3 半音でどちらかがスケール外」を増 2 度とみなす近似 (短 3 度の借用音も入る)
- 音色 (暗い音色・歪み) やテンポ・音域による暗さは数えていない

## 6. 明るさスコア (明るさの設定)

明るさの設定 (docs/harmony.md 11 章) の効き方を見るための連続値。`compose::brightness` (`crates/compose-std/src/compose/stats.rs`)、譜面の
`mood: { setting, brightness }` と GUI の曲情報 (「明るさ +1.4」)、`generate` の標準エラーにも出す。

| 内訳 | 数え方 | 範囲 |
|---|---|---|
| 旋法 | スケールの明るさ (lydian 1.0、major 0.75、mixolydian 0.35、dorian -0.35、minor -0.75、phrygian -1.0) を小節数で重み付けした平均 | -1〜1 |
| 和音 | 長三和音 (属七・長七を含む) +1、短三和音・減三和音 -1、sus・増 0 を鳴る長さで重み付けした平均 (主和音は 2 倍)。セットアップ (和声の無い 8 小節) は除く | -1〜1 |
| メロディ | lead / vox / keys の音のうち、主音から長 3・長 6・長 7 度の音の長さと、短 3・短 6・短 7 度の音の長さの (差 / 和) | -1〜1 |
| スコア | 2 × (0.4 × 旋法 + 0.35 × 和音 + 0.25 × メロディ) | -2〜2 |

```sh
cargo test --release -- --ignored brightness_report --nocapture     # 段階 × ジャンルの分布・重なり・スケールの内訳 (MOOD_SEEDS、既定 100)
cargo test --release mood_levels_keep_limits -- --nocapture         # 全段階で上限を守るか・段階の順にスコアが上がるか
```

- 曲名の明暗 (`title::Feel`) はスコアを丸めたもの (-0.5〜0.5 は中立の語だけ)
- 分布の表は docs/harmony.md 11.4。全体の平均は とても暗い -1.56 / 暗い -1.04 / 中間 +0.27 / 明るい +1.35 / とても明るい +1.74、
  おまかせ +0.02 (-1.32〜+1.59)
- `mood_levels_keep_limits` (5 段階 × 5 ジャンル × 12 シード) は `mood_limits` と同じ上限 (非ダイアトニック 0.15・彩り 0.9 / 8 小節・
  メロディの半音進行 0.15・増音程 0.04・場所外の sus 0.3)、`spice_rules` の dim / sus の条件と数、浮いた音 1% 未満、転調 1 回まで、
  8 / 16 / 32 小節、2:00〜5:00、曲名の語の明暗、段階の順の平均と隣の段階との重なり (ジャンルごと 0.4・全体 0.3 以下) を見る
- 半音の衝突は段階ごとの全ジャンル平均 0.03 未満 (`harmony_variety_and_clashes` と同じ) と、曲ごとに 0.12 を超える曲が 60 曲中 1 曲まで。
  チップチューンの短調は三角波のベースの経過音とリードの持続音が半音でぶつかる曲があり、0.12 を超える曲はおまかせでも短調 222 曲中 2 曲、
  「とても暗い」(全部短調) で 1000 曲中 19 曲、「暗い」で 12 曲ある (12 シードでは「とても暗い」のチップチューンに 1 曲)。
  平均は とても暗い 0.0087 / 暗い 0.0055 / 中間 0.0019 / 明るい 0.0040 / とても明るい 0.0004
- 音色・テンポ・音域による明暗はスコアに入れていない (5 章)

## 7. テストとレポートの置き場所

作曲のテストは `crates/compose/src/compose/tests/` に、目的別に分けて置いている ([development.md](development.md) の「テスト」)。回帰テストは領域ごとのファイル、
`#[ignore]` の計測レポートは `reports/` の同じ名前のファイル、複数の領域で使う補助 (`SEEDS`・`measure`・`render_one`・`rms_db`・
`Mood` / `mood`・曲全体の描画の指標を (ジャンル, seed) ごとに 1 回だけ描画して共有する `song` / `songs`) は `common.rs`。実行はどれも関数名で指定する (`cargo test --release -- --ignored <名前> --nocapture`、
回帰テストは `cargo test --release <名前> -- --nocapture`)。計測レポートは feature `reports` のときだけ入る: ルートで `-p` なしに流せば
入る (`apps/player` の dev-dependencies が有効にする)。`-p ibgm-compose` で流すなら `--features reports` を付ける (docs/compose_split_plan.md 5.3)。

テストの一覧 (1 行 1 テスト) はここに書かない (2026-12-15 にやめた。docs/compose_parallel.md)。各テストの意味はテストのコードの doc コメントを正とし、名前の一覧は `cargo test --release -p ibgm-compose -- --list` で出す。置き場所: 回帰テストは領域のファイル、曲全体を描画する重いテストは `render/` (ジャンル専用は `render/genre/<名前>.rs`)、ジャンル専用のテストと基準は `genre/<名前>.rs`、譜面のダイジェストは `digest.rs` と `digest/<ジャンル>.txt`。

計測レポートの一覧は `cargo test --release -p ibgm-compose --features reports --lib -- --ignored --list` で出す。何を測るか・環境変数は
各レポートの doc コメントに書いてある。

作曲以外のレポートは各ファイルのテストにある: `dj.rs` の `tempo_report`・`kind_distribution`・`skip_timing`・`soak`・`loudness_report` (繋ぎの音量の跳ね。回帰テストは `tail_transitions_keep_loudness`)、
`render.rs` の `fx_load`・`hit_timing_report`、`stretch.rs` の `stretch_report` (音程を保ったテンポの変更の品質と負荷。docs/tempo_stretch.md)。
伸縮の回帰テストは `stretch.rs` の `stretch_unity_is_bit_exact`・`stretch_returns_to_lock`・`stretch_keeps_pitch`・`stretch_continuous_change_is_clean` と、
`dj.rs` の `stretch_unity_mixer_is_bit_exact`・`stretch_drifts_toward_next_song`・`cut_approach_meets_halfway`・`drift_widens_overlap`・`beats_line_up_while_stretched`。

以下は、ジャンルや段を足したときに横断のテストで分けたもの・直したものの当時の記録。値はその後変わっているものがある (今の基準はテストのコード)。

テクノ (2026-12) で、横断のテストのうちジャンルの性質で分けたもの (理由は各テストのコメント):

- `mood_limits`: 短調の上限をトランスと同じ 90% に (短調系が基本)。
- `harmony_variety_and_clashes`: 彩りの種類の下限を 1 に (借用和音・減和音を入れないので、sus だけ)。
- `build_progressions`: ビルドの根音の列の種類の下限を 15 に (1〜2 コードの停滞)。型の種類 5 以上はそのまま。
- `melody_quality`: 同音の割合の上限 0.42・最頻リズムの割合の上限 0.6 (短いモチーフの反復)。ジャンル平均の目安はそのまま。
- `sound_chains`: リバーブの本数からランブルのリバーブを除く (100% wet でキックを伸ばす音作り)。

構成の型をジャンルごとに変えた段 (2026-12-14、docs/genre_character.md 5.5) で分けたもの (型の性格から来るもの。理由は各テストのコメント):

- `gap_keeps_tail_and_fills`: 漸進型・グルーヴ型のジャンルを除く (ドロップ前のギャップを使わない)。
- `build_progressions`: グルーヴ型を除く (ビルドが無い)。漸進型はビルドが最後の山の前の 1 回だけなので 150 シードで見る (他は 60)。
- `break_build_kick_fade`: 「ブレイク明けのビルドがある」の検査を break/drop 型・漸進型だけに (グルーヴ型はビルドが無く、歌もの型のビルド相当は B メロ)。
- `rev_crash_lengths`: グルーヴ型を除く (山を短い吸い込みで迎え、2 小節以上のリバースシンバルを使わない)。
- `melody_quality`: 漸進型は 2 度の割合の下限 0.05 (ビルドが 1 回だけで、順次で上がる vox のロングトーンが少ない。フック寄りの 0.04 はそのまま)。
  グルーヴ型は 2 度の上限 0.75 (ビルドの vox が無く、ヴァースに旋律を置かないので、旋律は主題とその変形だけ。NuDisco seed 1 で 0.72)。
- `synthwave_sound`: ヴァースのキックの型の検査から落ちサビ (種類は verse、キック無し) を除く (歌もの型で大サビの前に入る)。
- `wind_chime_is_smooth`: 上昇のチャイムは 120 曲まで探し、漸進型には求めない (上昇は落ちサビ・ブリッジの頭だけで、漸進型はどちらも使わない。
  グルーヴ型は 2 割前後の落ちサビだけ)。
- `master_highs` は基準 (-15.9 dB) を変えず、曲の側で戻した (下の「高域」)。
- `mood_levels_keep_limits`: ジャンルごとの隣の段階の重なりの上限 0.4 → 0.45 (型の性格ではない。psytrance の 1→2 は前から 0.40 で上限ちょうど、
  進行の引き当たりの揺れで 0.43。どちらの段階も長調が主)。

主題をジャンルごとに変えた段 ② (2026-12、docs/genre_character.md 5.5) で分けたもの:

- `melody_quality`: 主題がフック寄りのジャンル (techno・psytrance・edm・house・deephouse) は弱起の平均の下限を見ず、同音の上限 0.5・2 度の下限 0.05・音階の連続の割合の上限 0.35・最頻リズムの上限 0.6・強拍のコードトーン率の下限 0.35・リズムの種類の下限 4、跳躍後の反行率は見ない (1 つのフックが主題の 4 分の 3 を占める)。ジャンル平均の目安はそのまま。
- `melody_quality` (主題の音の動き方、2026-12、docs/melody.md 6.20): フック寄りの 2 度の下限 0.05 → 0.04 (3 音のフックを 3 度下へ平行移動して繰り返す DeepHouse seed 3 が 0.05 を少し下回る)。跳躍後の反行率 (0.5 以上) を bigroom・psytrance・pianohouse・deephouse で見るように戻した (peaktime は連打のスタブで例外のまま)。

ディープハウス (2026-12) で直したもの:

- `mood_limits`: 短調の上限を 90% に (短調系 8 割が基本)。
- `setup_bass_leads_into_next`: スウィングした clip の名前 (`_sw`) を落としてからパターンを比べる。
- `dj.rs` の `disjoint_genres_never_overlap_across`: house の位置を `GENRES` から探す (表示順の先頭がディープハウスになったため)。

ダブステップ (2026-12) で直したもの:

- `mood_limits`: 短調の上限を 85% に (短調 6 割 + ドリア 1 割が基本。100 曲で 68%)。
- `new_sounds_sane`: ダブステップのプリセット 5 種とキット `dub` を足した (しきい値はそのまま)。
- `dj::tests::tempo_follows_genre`: ジャンルの比率の範囲を固定の 12〜28% から一様 (1 / ジャンル数) の 0.6〜1.4 倍に (5 ジャンルで書いた幅と同じ比。8 ジャンルの一様 12.5% に 12% の下限は近すぎ、300 曲の揺れで deephouse 10.3% が落ちた)。
- ほかの横断のテスト (`intro_outro_kinds` の全拍のキック、`four_bar_grid`、`rhythm_accents`、`lead_harmony`、`stereo_width_and_mono`) は
  テストを変えずに作曲側で合わせた: セットアップ・イントロ・アウトロ・ビルドは 4 つ打ちのまま (重ねる繋ぎの相手とキックが揃う)、
  ウォブルの周期は 4 小節の段の env、展開直前のリズム変化はハーフタイムの中に残す、リードは 3 ボイス、ウォブルの広がりとパッドの幅で S/M を確保。

シンセウェーブ (2026-12) で直したもの:

- `mood_limits`: 短調の上限を 80% に (短調 55% + ミクソリディア・長調。曲によって短調の度数で書く腕もあるため)。
- `new_sounds_sane`: シンセウェーブのプリセット 6 種とキット `retro` を足した (しきい値はそのまま)。
- `dj::tests::forced_kind_sets_tempo_class`: 重ねない繋ぎ (Cut) の鎖を 60 → 90 曲に (キーの差の種類 10 以上を見る。9 ジャンルで
  乱数の並びが変わり、60 曲では 6〜8 半音が出ずに 9 種類だった。しきい値はそのまま)。
- ほかの横断のテストはテストを変えずに作曲側で合わせた: ヴァース以外は 4 つ打ちのまま (`intro_outro_kinds`・重ねる繋ぎ)、
  ヴァースのキックの差し替えは `acc_*` の小節に触れない (`rhythm_accents`)、転調の直前の小節のスネアのフィルはタムにしない
  (`modulation_at_section_head_with_herald`)、ギャップの吸い込みのリバースシンバルは半拍以上 (`rev_crash_lengths`。1 拍の
  ギャップの短いフィル 16 分 + 吸い込みの組み合わせ。他のジャンルの譜面を変えないためシンセウェーブだけで直した)、
  メロディの弱起 0.6 → 0.4・連打 2 → 1 音 (`melody_quality` のサビ頭の弱起の割合と同音連続)。
- 共通の処理の修正 (シンセウェーブの追加時に見つけたもの): 一時転調から戻るビルドの前で、転調の準備の遠いコードの上の主旋律が
  仕上げ (`melody::tidy`) で消えるのに、作曲時に有ったその音からビルドのロールを作っていた (ロールの判定が仕上げの前)。
  仕上げの後に元の音が残っていないビルドのロールを外す (`generate`)。回帰テスト `build_roll_after_away_return`
  (全ジャンル 300 曲 + 修正前に食い違った house 3198・trance 1553 / 2824・synthwave 962 / 1196)。5000 seed の走査で
  既存のジャンルの譜面が変わるのは house 1 曲・trance 7 曲 (どれもそのビルドのロールが無くなるだけ)。

ジャンルの数に依存していた書き方 (`setup_percussion_and_bass` の 300 曲、`dj.rs` のキーの差の計算、`ui.rs` のトグルの配列) は、
`GENRES` と作曲側と同じ `class_offset` を使う形に直した (閾値は変えていない)。

新しい指標を足すときは、計測レポートを `reports/` の領域のファイルに、しきい値の回帰テストを領域のファイルに置き、4 章の表に
テストの名前を足す。

## 作業の記録

新しい作業の記録はここに足さず、作業の文書 (docs/<作業>.md) に書く (並行の作業が末尾に追記して衝突するため。docs/compose_parallel.md)。

README や作業の途中から移した記録のうち、同じコマンドを流せば同じ値が出るもの (統計・音量・音の差・ファイルの大きさ) だけを置く。
描画や起動の速さのように機械と負荷で変わる値は書かない (描画の速さは `infinity-bgm-cli bench` で手元で測れる)。

### 連続再生の統計 (10 ジャンル化の前の値)

README の「トランジション」から移した。どれも 5 ジャンル (house / trance / EDM / euro-beat / chiptune) の頃の値で、
10 ジャンルでは測り直していない。上の「テンポとジャンル」の表も同じ 5 ジャンルの頃の `tempo_report` の結果。

自動選択の分布 (前の曲に合わせて作曲した曲 50 曲 (5 ジャンル) を順に 500 回繋いだ場合。`kind_distribution`):

| 種類 | 割合 |
|---|---|
| `long_mix` | 23.8% |
| `filter_sweep` | 21.0% |
| `echo_out` | 15.8% |
| `reverb_out` | 14.6% |
| `scratch` | 10.8% |
| `roll` | 7.8% (ループ長は 2 小節。以前は 1 / 2 / 4 小節 = 17 / 14 / 8 回) |
| `cut` | 6.2% |

300 曲の連続再生 (`tempo_report`、シード 11):

| | ジャンルの比率 (house / trance / EDM / euro / chip) | 同じジャンルが続く長さ (平均 / 最大) | 重なる種類の割合 | 重ねる組のテンポ差 0 / 1 / 2 / 3 BPM | 重ねない組の最大差 |
|---|---|---|---|---|---|
| 全ジャンル・自動 | 17 / 21 / 20 / 19 / 23% | 1.74 / 5 | 43% | 34 / 72 / 20 / 2 | 36 BPM |
| 全ジャンル・`long_mix` 固定 | 0 / 9 / 0 / 40 / 51% | 4.41 / 11 | 100% | 89 / 151 / 56 / 3 | — |
| 全ジャンル・`cut` 固定 | 17 / 22 / 19 / 22 / 20% | 1.20 / 4 | 0% | — | 36 BPM |
| house + EDM | 49 / — / 51 / — / — | 1.92 / 7 | 43% | 23 / 70 / 28 / 7 | 10 BPM |
| house + euro-beat | 48 / — / — / 52 / — | 3.26 / 11 | 43% (全て同ジャンルの組) | 41 / 70 / 17 / 0 | 36 BPM |

繋ぎの種類の割合 (全ジャンル・自動、299 回): `long_mix` 22.4%、`filter_sweep` 20.4%、`reverb_out` 14.7%、`scratch` 14.0%、
`echo_out` 10.4%、`roll` 10.0%、`cut` 8.0%。ジャンルの組で分けると、同じジャンルの組は重なる種類が 79%、テンポ域の近い
別ジャンルは 46%、テンポ域の遠い別ジャンル (重ねない区分のときだけ選ばれる) は 0%。


### プログレッシブハウスの追加 (2026-12-13)

- 音量: `proghouse_loudness` の 10 曲で RMS -16.1〜-14.4 dBFS・peak -1.0 dBFS・モノラル化 -0.85〜-0.54 dB・NaN 0。seed 1〜12 の `render` で RMS -16.9〜-14.4 dBFS。

### ハードスタイルの追加 (2026-12-13)

- 音量 (高域の直しの後。docs/sound_design.md「ハードスタイル」): `euphoric_loudness` の 12 曲で RMS -16.1〜-14.9 dBFS・peak -1.0 dBFS・モノラル化 -0.47〜-0.32 dB・NaN 0。seed 11・12・21〜24 の `render` で RMS -15.7〜-14.7 dBFS。`master_highs` の seed 1〜3 で 4〜22 kHz -14.9〜-14.6 dB (直す前 -16.1〜-15.9 dB)。

### J-core の追加 (2026-12-13)

- 音量: `jcore_loudness` の 10 曲で RMS -16.3〜-14.4 dBFS (ばらつき 1.92 dB)・peak -1.0 dBFS・モノラル化 -0.66〜-0.32 dB・NaN 0。seed 1〜12 の `render` で RMS -15.6〜-14.2 dBFS。
- fm4 の音色の折り返し (`jcore_fm_presets`、20 Hz〜いちばん低い成分の 0.9 倍の帯域の全体比): エレピ -110〜-130 dB・ベル -98〜-121 dB・ブラス -81〜-96 dB・リード -84 dB 前後・ベース -44〜-77 dB (A5〜A7。ベースは A1〜A3)。

### WASM 段 1 (2026-12-14。docs/plugins.md 4.1.26)

- エフェクト 1 つを単独で通したときの wasmtime とネイティブの出力の差の最大値 (20 秒の信号): filter・eq・crush・delay・reverb・width・duck・flanger・haas・notepan・hardclip は 0、
  drive 1.2e-7、chorus 2.4e-5、autopan・tremolo・ringmod 6.0e-8、comp 2.4e-7、phaser 1.3e-6、fm4 (8 音) 2.5e-7。
- 音の差 (baseline の 33 本の WAV): RMS・モノラル化の低下の差 0.000 dB、peak の差 0.001 dB 以下、サンプル差の最大 1.2e-4〜2.7e-4、差の信号の RMS −93〜−90 dBFS。

### WASM 段 3 (2026-12-14。docs/plugins.md 4.1.29)

- (A) エフェクト 17 種をすべて WASM に。音の差 (baseline の 38 本の WAV のうち変わった 35 本): RMS・peak・モノラル化の低下の差 0.000 dB、サンプル差の最大 2.5e-5〜2.6e-4、差の信号の RMS −109〜−89.5 dBFS。
- 段 3 の後 ((A) と、DJ のエフェクトをブロック単位にした (B)): 音量 (seed 5 の 8 ジャンル) RMS −16.22〜−14.95 dBFS、peak −1.00 dBFS、モノラル化 −1.29〜−0.32 dB、NaN 0。

### WASM 段 4 区切り 1 (2026-12-14。docs/plugins.md 4.1.30)

- シンセの切り出し (`ibgm-synth`、ネイティブのまま): baseline 304 ファイル一致。
- シンセを WASM に。音の差 (baseline の 38 本の WAV のうち変わった 36 本): RMS・peak・モノラル化の低下の差 0.000 dB。サンプル差の最大 2.4e-7〜1.5e-3
  (差の信号の RMS −159〜−88.8 dBFS)、ただし gen_deephouse 3.0e-2 (−59.9 dBFS)・gen_pianohouse 9.9e-3 (−69.0 dBFS)。
- 音量 (seed 5 の 8 ジャンル): RMS −16.22〜−14.95 dBFS、peak −1.00 dBFS、モノラル化 −1.29〜−0.32 dB、NaN 0。
- `builtin.wasm` 175 KB → 224 KB。

### WASM 段 4 区切り 2 (2026-12-14。docs/plugins.md 4.1.30)

- ドラムも WASM に、本体のネイティブの経路を消した。`builtin.wasm` 224 KB → 248 KB。
- 音の差 (baseline の 38 本の WAV のうち変わった 36 本): RMS・peak・モノラル化の低下の差 0.001 dB 以内。サンプル差の最大 1.2e-7〜7.3e-3
  (差の信号の RMS −151〜−75.5 dBFS)、ただし gen_deephouse 3.0e-2 (−59.9 dBFS)・gen_pianohouse 9.9e-3 (−68.9 dBFS)。
- deephouse・house の差は `pad` 1 トラックの位相のずれ: そのトラックの 10 秒ごとの RMS の差 0.0098 dB・0.0062 dB 以内、1/3 オクターブの帯域の差 0.0095 dB・0.0063 dB 以内。
- 音量 (seed 23 の 10 ジャンル): RMS −16.59〜−14.87 dBFS、peak −1.00 dBFS、モノラル化 −0.79〜−0.03 dB、NaN 0。

### 描画の並列化 (2026-12-14。docs/plugins.md 4.1.31)

- `--priority low` の手伝いのスレッドも QoS utility (`ps -M` の PRI 20。呼び出し側と同じ。normal のスレッドは 31)。

### プラグインの探索先と、組み込みの WASM を実行時に読む (2026-12-14。docs/plugins.md 4.1.32)

- 変更前は組み込みを登録簿を最初に引くときにコンパイルしていた (`generate` は引かないのでコンパイルしない。`render` はもともと払っていた)。
  後は起動時に必ず読むので、どのコマンドも起動が遅くなる。起動の時間のほぼ全部が `wasmtime::Module::new` (機械語への変換)。
- 参考 (実装していない): 変換結果をキャッシュすれば (`Module::serialize` の結果からの `Module::deserialize`)、起動の遅れはほぼ無くなる見込み。
  `Module::deserialize` は `unsafe` (中身を検査せずに機械語として実行する) なので、キャッシュのファイルを第三者が書き換えられる場所に置くと
  任意のコードを実行されうる。本体が書いた場所だけから読み、wasmtime の版・設定・元の `.wasm` のハッシュで鍵を付けること。
  wasmtime の `parallel-compilation` (依存に rayon が増える) でも変換は速くなる見込み (未計測)。
- 配布物は実行ファイル + `plugins/ibgm/builtin/builtin.wasm` (248,477 バイト)。
- `scripts/baseline.sh` (変更前のバイナリで取った基準と比べる): 304 ファイル全部一致 (譜面・ログ・PCM)。

### 組み込みの WASM を 1 プラグイン 1 ファイルに (2026-12-14。docs/plugins.md 4.1.34)

- `.wasm` の合計: 248,477 バイト (1 ファイル) → 1,755,408 バイト (21 ファイル。72〜132 KB、最大は `synth` 132 KB・`drum` 113 KB)。
- 組み込みは実行ファイルの横の `plugins/` から読み、ファイルごとに別のスレッドで変換する。
- `scripts/baseline.sh compare`: 304 ファイル全部一致。

### プラグインの元のソースを 1 プラグイン 1 クレートに (2026-12-14。docs/plugins.md 4.1.35)

- `.wasm` の合計 (組み込み 21 + 見本 1): 1,828,251 → 1,820,521 バイト。
- プラグイン 1 つのソースに触れたときにビルドし直す範囲が狭くなる。その代わりクレートが 7 個 → 23 個に増え、ネイティブの cdylib 21 個をリンクする。
- `scripts/baseline.sh compare`: 304 ファイル全部一致。
