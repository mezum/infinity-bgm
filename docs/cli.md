# CLI の使い方

README から移した説明。入口は [README](../README.md)。

CLI の実行ファイルは `infinity-bgm-cli` (Windows は `infinity-bgm-cli.exe`。ふつうのコンソールのアプリ)。GUI は別の実行ファイル `infinity-bgm` ([gui.md](gui.md))。
`infinity-bgm` に CLI のコマンド (`play` など) を渡すと、`infinity-bgm-cli` を使うよう案内するエラーになる。

引数なしで起動すると (ダブルクリックなど)、版の番号と「ふだんは GUI の `infinity-bgm` を使うのがおすすめ」という案内を標準エラーに出し、既定の設定で `play` (画面なしの無限再生) を始める。止めるには Ctrl+C か、コンソールの窓を閉じる。このときエラーで終わる場合は、窓がすぐ閉じないよう Enter キーを待つ。

## 描画 (`render`)

```sh
./target/release/infinity-bgm-cli render examples/neon_highway.yaml -o out.wav            # 16bit
./target/release/infinity-bgm-cli render examples/neon_highway.yaml -o out.wav --bits 24  # 24bit
./target/release/infinity-bgm-cli render examples/neon_highway.yaml -o out.wav --render-threads 1  # 描画を 1 スレッドで (既定は下の --render-threads)
```

`render` を実行すると、レンダリング時間、ピーク、RMS、NaN の有無、各セクションの開始時刻を表示する。

## 古い形の譜面の変換 (`convert`)

```sh
./target/release/infinity-bgm-cli convert old.yaml -o new.yaml   # 1 ファイルを変換して別の名前で書く
./target/release/infinity-bgm-cli convert scores                 # フォルダの中の .yaml を全部その場で書き換える (ファイルも何個でも)
```

`tracks:`・`master:` で書いた古い形の譜面を、今の形 (`nodes:`。[score_format.md](score_format.md)) に変換する。作曲と同じ下ろし方で、音は変わらない (同じ PCM)。
`tracks:` より前の文 (先頭の項目・clips・コメント) はそのまま残し、トラック・マスターの行頭のコメントは、そのトラックの最初のノードの前に移す。行末のコメントは消える。
変換した文を読み直して元の譜面と同じになることを確かめてから書く。既に今の形のファイルは飛ばす。
古い形の譜面を `render`・`play`・`generate --after` に渡すと、このコマンドを案内するエラーになる。`--resume` で前回の曲が古い形なら、読めない譜面と同じく新しい曲から始める。

## 作曲 (`generate`)

```sh
./target/release/infinity-bgm-cli generate --genre uplifting --seed 42 -o song.yaml   # 作曲して譜面を保存
./target/release/infinity-bgm-cli render song.yaml -o song.wav                     # 音にする
./target/release/infinity-bgm-cli generate -o song.yaml                            # ジャンルもシードもおまかせ
```

| オプション | 説明 |
|---|---|
| `--genre` | ジャンルの id か別名 (一覧は [README](../README.md#ジャンル) の「ジャンル」)。省略時はシードから選ぶ。旧名で書いた譜面・設定ファイルも読める |
| `--seed N` | 乱数シード。同じジャンル・シード・オプションからは常に同じ曲になる。省略時は時刻から決めて表示する |
| `--bpm N` | テンポを固定する。省略時はジャンルごとの範囲 ([compose.md](compose.md) の「ジャンル別のパラメータ」) から中央寄りに選ぶ。範囲外の値は注意を出してそのまま使う |
| `--title T` | 曲名。省略時は曲ができてから自動で付ける (下の「曲名の決め方」) |
| `--mood -2〜+2\|名前\|auto` | 明るさの設定 (下の「明るさの設定」)。省略時は auto (おまかせ) |
| `--after FILE` | 前の曲の譜面。DJ で重ねても濁らないよう、テンポ (前の曲から ±2 BPM 程度をジャンルの範囲に収める。重ねる繋ぎを前提にする)・キー (同じキーか 5 度関係)・イントロのコードを合わせる ([dj_engine.md](dj_engine.md) の「曲の繋ぎ目の和声」)。`--genre` を省くと前の曲のテンポに近いジャンルから選ぶ。指定したジャンルの範囲が離れていて 3 BPM 以内に寄せられないときは注意を出す |
| `-o FILE` | 出力先。省略時は標準出力 |
| `--stats` | メロディの品質指標とセクションごとの発音密度を表示する (検証用) |

曲名の決め方 (`crates/compose-std/src/compose/title.rs`、語彙は `crates/compose-std/src/compose/title_words.txt`): 語ごとに品詞・テーマ (レース・都会・祝祭・宇宙・時間帯・自然・冒険・ファンタジー・ミステリー・サイバー・レトロゲーム・パズル・日常・アクション・スポーツ)・明暗・勢い・分類のタグを持たせ、先頭の語を選んでから、その語の品詞とタグで次に来られる語を絞る (形容詞 / 自動詞の現在分詞 / 名詞の修飾語 → 修飾して自然な分類の名詞 (Falling + Leaves・Night + Drive)、「X of」→ X が取れる場所・時間・抽象などの語、名詞は単独か The + 名詞)。名詞は先頭の語と同じテーマか相性の良いテーマ (宇宙 × 時間帯、自然 × 時間帯、サイバー × レース など) から選ぶ。曲名は作曲が終わってから曲の性質に合わせて付ける: 明暗 (明るさスコア (下の「明るさの設定」) を丸めたもの。-0.5〜0.5 は中立) で明るい曲に暗い語 (Haunted・Midnight など)、暗い曲に明るい語 (Sunny・Picnic など) を使わず、勢い (ジャンル・テンポ・ドロップの割合・キックの密度) で勢いのある曲に穏やかな語、穏やかな曲に勢いのある語を使わない。テーマはジャンルごとの重み (各ジャンルの `DEF` の `themes`) で傾ける (例: piano-house → 都会・日常・時間帯、uplifting → 宇宙・時間帯・自然、big-room → 祝祭・サイバー・アクション、eurobeat → レース・都会・アクション、chiptune → パズル・冒険・ファンタジー)。乱数は曲名専用なので曲名が曲の中身を変えることはなく、同じシードなら同じ曲名。連続再生では直近 4 曲と同じ単語、直近 1000 曲と同じ曲名を避ける。実在の作品名に当たる組み合わせは弾く。

### 明るさの設定 (`--mood`)

| 値 | 名前 | スケール (重み) | 進行・借用和音・転調 |
|---|---|---|---|
| `auto` (既定) | おまかせ | ジャンルの重みのまま (曲ごとにばらつく) | ジャンルの重みのまま (明るさの設定が無かった頃と同じ乱数の使い方なので、同じシードから同じ曲になる) |
| `-2` / `very-dark` | とても暗い | minor 0.6 / phrygian 0.4 | 暗い素材 (i–iv–v など) を強く選び、長調の iv・bVI-bVII を増やし、ドリアの IV を入れない。上げる転調をしない (ユーロビート・チップチューンの転調は残す)。一時転調は下へだけ |
| `-1` / `dark` | 暗い | dorian 0.5 / minor 0.5 | 同じ向きに弱く。一時転調は下へだけ |
| `0` / `neutral` | 中間 | mixolydian 0.5 / dorian 0.5 | 選んだ旋法と逆向きに寄せて中間に近づける |
| `+1` / `bright` | 明るい | major 0.5 / mixolydian 0.5 | 明るい素材を弱く選び、長調の iv を入れない。一時転調は上へだけ |
| `+2` / `very-bright` | とても明るい | lydian 0.4 / major 0.6 | 明るい素材 (I–IV–V など) を強く選び、セカンダリードミナントを増やす。上げる転調を 2 倍に。一時転調は上へだけ |

ジャンルの文法で成立しないスケールは外す (ジャンルごとの `GenreDef::mood_scales`)。dim / sus の絞り込みと非ダイアトニックの
上限はどの段階でも同じ。重ねる繋ぎでは、選んだスケールのまま前の曲と同じ音の集合 (相対調) か 5 度隣のキーにする。譜面の `mood:` に
設定 (`setting`: -2〜2、おまかせは省略) と、曲から求めた明るさスコア (`brightness`: -2 暗い〜2 明るい。旋法・和音の長短・メロディの
長短の音程から) を書く (表示用。レンダリングには使わない)。根拠と計測は [docs/harmony.md](harmony.md) 11 章、スコアの定義は
[docs/metrics.md](metrics.md) 6 章。段階ごとのスコアの平均は -1.56 / -1.04 / +0.27 / +1.35 / +1.74 (おまかせ +0.02。5 ジャンルでの計測、[docs/harmony.md](harmony.md) 11.4)。

曲名・ジャンル・シード・テンポ・キー・長さ・明るさは標準エラーに出る。生成した譜面は普通の譜面なので、手で編集してから `render` できる。各ジャンルの生成例は `examples/gen_*.yaml`、前の曲に追従させた 2 曲組は `examples/pair_a.yaml` / `pair_b.yaml` (シードと選び方は [docs/examples.md](examples.md))。

## play: ヘッドレスの無限再生

```sh
./target/release/infinity-bgm-cli play                                        # 作曲しながら無限再生
./target/release/infinity-bgm-cli play --genre uplifting,eurobeat --seed 42      # ジャンルを絞る / 曲順を再現する
./target/release/infinity-bgm-cli play examples/neon_highway.yaml examples/sunset_drive.yaml   # 譜面を巡回
./target/release/infinity-bgm-cli play --list-devices                       # 出力デバイス一覧 (* が既定)
./target/release/infinity-bgm-cli play a.yaml b.yaml --device "MacBook" --transition long_mix --volume 0.3
```

| オプション | 説明 |
|---|---|
| `譜面.yaml ...` | 巡回して次々に再生する譜面。省略すると 1 曲ずつ作曲し続ける |
| `--genre a,b,...` | 作曲するジャンルを絞る (名前は `generate` の `--genre` と同じ)。省略時は全ジャンル |
| `--device 名` | 出力デバイス。完全一致か、大文字小文字を無視した部分一致。省略時は OS の既定。`null` で音を出さずに実時間より速く回す (長時間試験用) |
| `--transition 種類` | トランジションの種類を固定する (`auto` で自動選択、既定) |
| `--save-dir DIR` | 供給された譜面の保存先 (既定は起動時のカレントディレクトリの `scores`。下記) |
| `--volume 0〜1` | マスター音量 (既定 0.8) |
| `--priority low\|normal` | ワーカー (作曲 + レンダリング) のスレッドの優先度。`low` (既定) は macOS が QoS utility、Windows が `THREAD_PRIORITY_BELOW_NORMAL`。`normal` は OS の既定のまま。次の曲が間に合わない (「次の曲待ちの延長」が出る) ときは `normal` を試す |
| `--render-threads N` | 1 曲の描画に使うスレッド数 (ワーカーを含む。既定は 2 と「論理コア数 − 1」の小さい方、下限 1)。配線のノードを、入力の描き終わったものから空いたスレッドで描く (docs/node_graph.md 5.3) (`render`・`bench`・`gui` も同じ)。手伝いのスレッドも `--priority` と同じ優先度。数を変えても PCM は 1 ビットも変わらない。ゲームや配信と同じ機械では既定 (2) のままか 1 を勧める |
| `--stop-after N` | N 回トランジションしたら終了する (試験用) |
| `--seed N` | トランジション選択の乱数シード |
| `--skip-every 秒` | 一定間隔でスキップを送る (試験用。トランジション中は無視される) |
| `--mood -2〜+2\|名前\|auto` | 作曲する曲の明るさ (上の「明るさの設定」。既定 auto) |
| `--stretch auto\|off` | 音程を保ったテンポの変更 ([dj_engine.md](dj_engine.md) の「トランジション」の「音程を保ったテンポの変更」)。`auto` (既定) は今の曲と次の曲が中間のテンポで落ち合うように歩み寄る。`off` は伸縮しない (以前と同じ音) |

2 秒ごとに状態を 1 行表示する (曲名、位置、セクション、次の曲、レンダリング進捗、トランジション (roll はループ長、次の曲待ちはその旨)、レベル、アンダーラン数、CPU 時間の目安)。加えて、次の曲が届いたとき (作曲 + レンダリングにかかった秒数と、必要になるまでの残り秒数) とトランジションが終わったとき (種類、次の曲待ちの延長だったか、テンポ、A / B の伸縮の倍率) に 1 行ずつ出す。状態の行の BPM は実テンポ (本来のテンポ × 再生速度) で、括弧内が倍率 (例 `128.1bpm (+5.0%)`)。Ctrl+C で終了。

再生した譜面は全て `日時(UTC)-連番_タイトル.yaml` で保存する。既定の保存先は起動時のカレントディレクトリの `scores` (無ければ作る。GUI も同じ)。カレントディレクトリが取れなければ警告を出して OS 標準の場所 (下記) に保存する。書き込めないときは再生は止めず、曲ごとにエラー (`譜面の保存: ...`) を出して保存だけ飛ばす。以前の版は既定で macOS が `~/Library/Application Support/infinity-bgm/scores`、Windows が `%APPDATA%\infinity-bgm\scores`、その他は `$XDG_DATA_HOME` (無ければ `~/.local/share`) の下の `infinity-bgm/scores` に保存していた (移行はしないので、残っている譜面は必要なら手で移す)。

長時間の安定性は `--device null --stop-after 40` で確かめられる (実時間より速く数十回のトランジションを回す。`ps -o rss= -p <pid>` などでメモリが増え続けないことを見る)。DJ 処理だけの試験は `cargo test --release -- --ignored soak` (60 回繋いで NaN・クリップ・待ちが無いことを確認)。

## mix: 2 曲を繋いで WAV に書き出す (検証用)

```sh
./target/release/infinity-bgm-cli mix examples/neon_highway.yaml examples/sunset_drive.yaml --transition all -o out.wav --excerpt 8
./target/release/infinity-bgm-cli mix examples/neon_highway.yaml examples/sunset_drive.yaml --transition roll --loop-bars 4 -o roll4.wav --excerpt 4
./target/release/infinity-bgm-cli mix examples/pair_a.yaml examples/pair_b.yaml --transition long_mix -o pair.wav --excerpt 8   # --after で合わせた組
```

A の頭から B のミックスアウト位置までを書き出す。`--excerpt 秒` を付けると、トランジションの前後その秒数だけにする。`--transition all` は全種類を `out_<種類>.wav` に書き出す。`--loop-bars 1|2|4` は roll のループ長を固定する (取れない位置なら自動)。`--stretch auto|off|倍率` は伸縮 (既定 auto。A の頭から B を積むので、A は曲全体を使って歩み寄りの倍率まで寄せる)。倍率 (0.95〜1.05) を書くと再生中の曲を常にその倍率で鳴らす (検証用)。各トランジションについて、開始・B の入り・終了の時刻、ピーク、NaN の数、トランジション前後 1 秒の最長無音とクリック指標 (サンプル間の段差 ÷ 周囲の平均段差。元の曲の値と比べる)、拍位置のずれ (下記) を表示する。

拍位置のずれは、音からは検出せず、譜面のキック位置とデッキの読み出し位置から直接計算する (`dj::verify_alignment`。音は描画しない)。重なる種類は、トランジション中の B の各キックが鳴る瞬間 (デッキ B の読み出し位置がキックのフレームを過ぎた瞬間) の A の拍位置 (デッキ A の読み出し位置) と、そのキックの B の拍位置の差を 1 拍で割った余り。付点 8 分や 3-3-2 の裏のキックも自分の拍位置ごと比べるので、グリッドが揃っていればずれは 0 (16 分のグリッドに乗らないキックは数えない)。カット系は、B が入った瞬間の B の拍位置と、開始直前の A の位置から A のテンポで延ばした拍位置の差 (スクラッチ・ロールで A が飛んでも元の拍で比べる)。表示の「比べた数」は比べたキックの数 (カット系は 1)。

## 速さの計測 (`bench`)

```sh
cargo run --release -p infinity-bgm-cli -- bench                        # 5 曲 (ジャンルを登録順に巡回) 作曲 → レンダリング + 無音での fx の負荷
cargo run --release -p infinity-bgm-cli -- bench --songs 10 --no-fx     # 10 曲。fx の表は省く
cargo run --release -p infinity-bgm-cli -- bench --genre j-core --seed 3 # ジャンルとシードを指定 (--genre はカンマ区切り)
cargo run --release -p infinity-bgm-cli -- bench --priority normal      # ワーカーの優先度を「標準」にして測る (既定は再生時と同じ low)
cargo run --release -p infinity-bgm-cli -- bench --no-ftz               # 非正規化数の対策 (FTZ/DAZ) を外して比べる (x86-64 のみ意味がある)
cargo run --release -p infinity-bgm-cli -- bench --render-threads 1     # 描画を 1 スレッドで測る (既定は再生と同じ --render-threads の既定)
```

CPU 名・論理コア数・ビルドの種類 (debug なら警告)・SIMD・FTZ/DAZ の有無・優先度と、曲ごとの長さ / レンダリング時間 / 実時間比 (曲の長さ ÷ レンダリング時間)、合計と「3 分の曲あたりの秒数」を出す。間引きなしの全速で、再生中のワーカーと同じ優先度・同じ描画のスレッド数 (`--render-threads`) で測る。配信 (OBS + ゲーム) を動かしたまま実行すると、配信中にどれだけ余裕があるかが分かる。再生中のワーカーは「次の曲が必要になる約 15 秒前」に間に合うよう CPU 割合を下げて (下限 15%) 作るので、実時間比が 1 を大きく超えていれば (例: 3 分の曲を 30 秒以内) 間に合う。

後半の表は、パッド 8 トラックにエフェクトを 1 種類ずつ挿し、1 音のあと 60 秒の無音を流したときの音声 1 秒あたりの処理時間 (音あり / 無音) と、無音の区間の出力に残った非正規化数の数。無音の方が遅ければ非正規化数で遅くなっている ([development.md](development.md) の「非正規化数」)。
