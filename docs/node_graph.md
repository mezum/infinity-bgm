# ノード配線方式の描画 (仕様の案)

描画 (譜面 → 48 kHz ステレオ PCM) を、トラックごとに「音源 → エフェクトの列 → 音量・パン → マスター」と重ねる今の作りから、
ノードを配線でつなぐ作り (sender / receiver) に替える。この文書は実装の前の仕様の案で、ユーザーの確認を取ってから実装に入る。

- 前提: 2026-12-17 にユーザーが示した仕様と、選択式で確認した決定 8 点 (下の 0 章)。**決定は変えない**。
- 範囲: 曲の描画 (`crates/core/src/render.rs`)・譜面の形 (`score.rs`)・プラグインの受け渡し (`crates/sdk`・`wasm.rs`)・作曲の組み立て (`Builder`)。
  DJ のミキサー (`crates/player/src/dj.rs`。繋ぎ方のエフェクトを `Fx::from_kind` で直に使う) は範囲の外で、今のまま。
- いまのコードについての記述は、読んで確かめたもの。確かめられなかった点は「未確認」と書く。
- 10 章の D1〜D26 は 2026-12-17 に扱いが決まった (ユーザーが選んだもの 8 点と、推奨の案で進めるもの。0 章の 2 つ目の表と 10.1・10.2)。本文はその形で書いてある。「(10 章 Dn)」「(Dn)」は 10 章の表の参照。
  決定を反映して新しく出てきた点 (N1〜N8) は 10.3 に、案と推奨つきで並べてある。2026-12-18 に全部決まった (N1・N4 はユーザーが a を選び、ほかは推奨の a で進める。0 章の 3 つ目の表)。

## 0. 決まっていること

ユーザーの仕様 (要点):

- トラックは clip を元にイベントや値ストリームを出す。どのノードも、配線がループしない限りイベント・値ストリームを入出力できる。
  renderer ノードに入った値ストリームが描画の結果になる。
- 出す側は、出力に必ず「セマンティック名」(既定の名前か譜面で付けた名前)、「セマンティック内番号」(0 始まり。負の数・飛び番号は禁止。長さは宣言の時に固定)、
  「チャンネル名」(`left`・`right`・`value`。ほかは未定義) を付ける。受ける側は、入力ポートごとに「出力ノードの ID + セマンティック名 + 番号」で受け取る。
- チャンネルは入力ポートの宣言の名前が優先で、別のチャンネルを明示できる。`left`/`right` から `value` は自動で作らない。モノラルは `value`。renderer は `value` を受けない。
- 配線は描画の開始時に確定し、曲の途中では変えない (代わりに multiplexer や重みつきの mixer を使う)。
- ループは loopback-send / loopback-receive で遅らせて受け取る。同じチャンクの中で閉じるループは禁止。
- 1 つの出力を複数のポートにつなぐのは許す。

決定 (2026-12-17):

| # | 項目 | 決定 |
|---|---|---|
| 1 | 和音 | 多声イベント (音符の番号つき。音源のノードが中で声を割り当てる) が基本。声ごとに配線したい所だけ「声に分けるノード」で N 本の単音の流れ (番号 0〜N-1) にする |
| 2 | ループバックの遅れ | サンプル数で宣言 (下限あり)。エンジンはループを含む部分だけ、その遅れ以下の区切りで回す。チャンクの大きさで音が変わらない |
| 3 | 遅れの補正 | 各ノードが遅れを宣言し、エンジンが合流点で自動で揃える。ループの中は揃えない |
| 4 | 値ストリームの細かさ | すべて 1 サンプルごと |
| 5 | `value` → `left`/`right` | 自動では配らない。入力ポートの側でチャンネルを明示すればつながる |
| 6 | 合流 (1 つの入力ポートに複数の出力) | 禁止。mixer のノードを通す |
| 7 | 移行 | 譜面も作曲のコードもすべて配線に書き換える。今の形を省略記法としては残さない。保存済みの譜面は読めなくなるので、変換の道具を用意する |
| 8 | 時期 | いま動いている 2 作業のあと、「残響の共有」の前。残響の共有は配線の上で作る。仕様の文書を先に書いて確認を取る |

この文書の 10 章の決定 (2026-12-17、ユーザー):

| # | 項目 | 決定 |
|---|---|---|
| D18 | 作曲の書き換え方 | a: 作曲は「まとまり」(ストリップ) で組み、最後に配線へ変換する。まとまりで書けない所だけノードを直接書く |
| D1 | パラメータの変化 | a: 配線の上は 1 サンプルごとの値ストリーム。プラグインには制御ブロック (32 サンプル) の頭の値を `set` で渡す |
| D14 | マスター・リミッタ | **c: リミッタ (と帯域制限) も普通のノード**。renderer は受け取った値をそのまま結果にする。作曲の変換は必ず置く。書き忘れの扱いは 4.12 |
| D13 | ノード ID | **b: グループは別の項目**。ID は自由な名前 (文字は `a-z`・`0-9`・`_`・`-`・`/`。`/` に意味は持たせない)。ノードごとに `group:` を持ち、ダイジェストの単位は group。役割の項目は置かない (種類 `type` で足りる。6.8) |
| D8 | サイドチェイン・duck の遅れ | a: 揃える。該当する曲は PCM が変わるので、その段で差を測って報告する (9 章の段 1b) |
| D10 | ループバックの遅れの下限 | a: 256 サンプル (`MAX_BLOCK`) |
| D9 | ループの中の遅れ | a: ループの部分を 1 つの箱とみなし、外からの入口だけ揃える |
| D7 | クラップの前打ち | a: 音源の遅れの宣言にする |
| D2〜D6・D11・D12・D15〜D17・D19〜D26 | (10.2) | 推奨の案 (a) で進める。異論があれば変える |

10.3 の新しく出てきた点の決定 (2026-12-18、ユーザー):

| # | 項目 | 決定 |
|---|---|---|
| N1 | renderer に NaN・無限大が来た時 | a: その値だけ 0 にし、数を数えて描画の後に知らせる。有限の値はそのまま |
| N4 | 遅れのあるノードに渡す拍の位置と制御ブロックの位置 | a: 音楽の時刻に揃える (入力の遅れ L のノードには L だけ前の位置)。段 1b で入れる |
| N2・N3・N5〜N8 | (10.3) | 推奨の案 (a) で進める |

## 1. 目的と用語

### 1.1 目的

- **残響の共有 (センド)**: 今は「センド / バスは無い」(docs/score_format.md「既知の制限」) ので、リバーブはトラックごとに挿す。
  配線なら、複数のトラックの信号を 1 つのリバーブへ送れる (1 つの出力を複数に配る + 重みつきの mixer)。
- **サイドチェイン・ダッキングを特別扱いしない**: 今は `comp` の `source:`・`duck`/`notepan` の `source:` がトラック名を文字列で持ち、
  エンジンが「サイドチェインの段」(`sc_levels`) を組んで順番を決めている。配線なら、ただの入力ポートになる。
- **声ごとの処理・帰還**: 和音の声ごとに違うフィルタを掛ける、ディレイの帰還路に別のエフェクトを挟む、といった今の直列の列では書けない形を書けるようにする。
- **オシレータのプラグインの道** ([7.4](#74-オシレータのプラグインとの関係)): 「声ごとの列をバッファで受け渡す」という既定の方針を、ノードのポートの形で一般化する。

### 1.2 用語

| 用語 | 意味 |
|---|---|
| ノード | 配線の 1 つの箱。種類 (`type`) と ID と パラメータ と 入力ポート・出力を持つ。トラック・音源・エフェクト・mixer・renderer など (4 章) |
| ノード ID | 曲の中で一意の名前。配線はこれで相手を指す |
| 出力 | ノードが出す信号の束。**セマンティック名**・**番号の長さ**・**チャンネルの組**・**型** (値ストリームかイベントか) を宣言する |
| セマンティック名 | 出力の役割の名前 (`audio`・`notes`・`pitch` など)。種類ごとの既定があり、譜面で付けられるもの (トラックのオートメーションの出力など) もある |
| セマンティック内番号 (番号) | 同じ名前の出力の中の何本目か。0 始まり、飛び番号なし。長さは宣言の時に決まり、曲の途中で変わらない (例: 声に分けるノードの `pitch` は声の数だけ) |
| チャンネル | 1 本の信号の中の `left`・`right`・`value` のどれか。ステレオは `left` と `right` の 2 チャンネル、モノラルは `value` の 1 チャンネル |
| 入力ポート | ノードが受ける口。名前・型・チャンネルの組を宣言する。1 つの入力ポート (のチャンネル) には出力 (のチャンネル) が 1 つだけつながる (決定 6) |
| 値ストリーム | 1 サンプルごとの f32 の列 (決定 4)。音声もオートメーションの値もこれ |
| イベント | 時刻 (チャンクの中のサンプル位置) つきの出来事の列。音符の開始・終了 (2.2) |
| renderer | 曲の出力のノード。ここに入ったステレオの値ストリームが、そのまま PCM になる (帯域制限・リミッタは手前の普通のノード。D14) |
| グループ (`group`) | ノードの所属を表す名前 (今のトラック名に当たる)。ダイジェストと計測 (ステム) の単位。配線の解決には使わない (D13) |
| チャンク | エンジンが 1 回にまとめて描く長さ (今の `SEG` = 8192 フレームに当たる)。音はチャンクの大きさに依存しない (5.4) |
| ブロック | ノード (プラグイン) を 1 回呼ぶ長さ。今の `MAX_BLOCK` (256) 以下 |
| 制御ブロック | 今の `CTRL` (32 サンプル)。曲頭からの位置が 32 の倍数の所で、ノードに時刻の情報 (`Ctx`) とパラメータの値を渡す |
| 遅れ (latency) | ノードが入力に対して出力を遅らせるサンプル数 (オーバーサンプリングの FIR、先読みのリミッタなど)。エンジンが揃える (5.5) |
| ループバック | loopback-send と loopback-receive の対。send に入れた信号が、宣言したサンプル数だけ遅れて receive から出る。配線の中のループはこれを通るものだけ許す |

## 2. データの型

### 2.1 値ストリーム

- 1 サンプルごとの f32 (決定 4)。1 本 = 1 チャンネル。ステレオの出力は `left` と `right` の 2 本。
- 音声も、オートメーションの値も、声に分けた音の高さ・ゲート・ベロシティも、同じ型。型の上では区別しない (区別は入力ポートの名前と宣言でする)。
- 値の範囲は決めない (音声は普通 ±1 の付近、ゲートは 0/1、音の高さは MIDI 番号 (10 章 D22))。
  第三者のノードの出力は、今の `Fx::check` と同じく、NaN・無限大・過大 (±`GUARD_LIMIT` を超える) ならそのブロックを 0 にする。

### 2.2 イベント

イベントは `(at, 出来事)` の並び。`at` はチャンク (ノードに渡すときはブロック) の頭からのサンプル位置で、昇順。

| 出来事 | 中身 | 今の対応 |
|---|---|---|
| `NoteOn` | `id` (u32、音符の番号)、`midi` (`Option<f32>`。None は音高なしの打撃)、`vel` (0〜1)、`legato` (bool)、`len` (ノートの長さ、サンプル) | `BlockEvent::NoteOn` (`pre` は外す。D7) |
| `NoteOff` | `id` | `BlockEvent::NoteOff` |

- **多声** (決定 1): 同じ時刻に複数の `NoteOn` があってよい。`NoteOff` は `id` で対応する `NoteOn` を指す。
  `id` はトラックのノードの中で一意 (今の `Resolved::events` と同じく 1 から順に振る)。
- **同じサンプルの並び**: `NoteOn` を先、`NoteOff` を後 (今の `events` の並べ方。モノシンセの連打・レガートのため)。同じ種類どうしは出した順。
- `len` はノートオンの時点で長さを知らせる (ドラムの逆再生 `reverse` が使う)。譜面から作るイベントなので先が分かる。
  ノードが新しく作るイベント (声に分けるノードの声ごとの `NoteOn` など) も、元の `len` をそのまま写す。
- ほかの出来事は置かない:
  - **パラメータの変化はイベントにしない**。値ストリームで入力ポートに入れる (10 章 D1)。
  - **テンポ・拍の位置はイベントにも値ストリームにもしない**。エンジンが全部のノードに制御ブロックごとに `Ctx` (`sr`・`spb`・`beat`・`frame`) を配る (今と同じ。10 章 D4)。
- イベントはチャンネルを持たない (10 章 D5)。番号は持つ (声に分けるノードの `notes[0..N]`)。

### 2.3 今の `BlockEvent` とオートメーションの行き先

| 今 | 配線の後 |
|---|---|
| `BlockEvent::NoteOn`・`NoteOff` | イベント (2.2) |
| `BlockEvent::Set(index, v)` (オートメーション。制御ブロックの頭で送る) | 値ストリーム。トラックのノードが env clip から出し、受け手のパラメータのポートにつなぐ。プラグインへの渡し方は今と同じ `set` (制御ブロックの頭の値。10 章 D1) |
| `BlockEvent::Control(Ctx)` | 配線しない。エンジンが全ノードに配る |
| `Lane` (`param:` の付いた env clip の配置。`volume`・`pan`・`input`・音源のプロパティ・`fx.<種類>.<名前>`) | トラックのノードの値ストリームの出力 (名前は譜面で付ける)。`volume`・`pan` は fader ノードの、`input` は gain ノードの、`fx.*` はそのエフェクトのノードのパラメータのポートへの配線になる |
| `Source::Notes` の `triggers` (duck・notepan が作られる時に受け取る、参照先トラックのノートの開始位置の全部) | イベントの入力ポート `triggers` (`NoteOn` の時刻だけを使う) |
| `Source::Signal` の `sc` (comp が参照先トラックの「fx 通過後・volume 前」の信号を受ける) | 値ストリームの入力ポート `sidechain` (ステレオ) |

オートメーションの値の中身: 今の `Lane::value` は制御ブロックの頭 (32 サンプルごと) だけで値を求め、間は同じ値のまま。
配線の後も、トラックのノードは**同じ 32 サンプルの階段**の値を 1 サンプルごとの列として出す (PCM を一致させるため。1 サンプルごとの補間に変えるかは 10 章 D2)。

## 3. 出力の宣言と入力ポートの解決

### 3.1 出力の宣言

各ノードの種類 (またはプラグインのマニフェスト) が、出力を次の形で宣言する。

| 項目 | 規則 |
|---|---|
| セマンティック名 | 小文字の英数字と `_`。`.`・`:`・`[`・`]`・`/` は使えない (参照の書き方で使うため)。1 つのノードの中で重複しない |
| 型 | 値ストリームかイベント |
| 番号の長さ | 1 以上。ノードのパラメータで決まってよい (声の数など) が、作った後は変わらない。上限は 10 章 D12 (撤廃。桁違いの値だけ止める) |
| チャンネルの組 | 値ストリームは `[left, right]` か `[value]`。イベントは無し |
| 既定の出力 | 種類ごとに 1 つ (最初に宣言した出力)。参照で名前を省くとこれ |

既定の名前 (組み込み):

| 名前 | 型・チャンネル | 出すノード |
|---|---|---|
| `audio` | 値、`[left, right]` | 音源・エフェクト・mixer・fader・gain・multiplexer・lag・loopback-receive |
| `notes` | イベント | track (音符)、声に分けるノード (声ごと)、イベントの合流 |
| `pitch`・`gate`・`velocity` | 値、`[value]` | 声に分けるノード (声ごと) |
| 譜面で付けた名前 | 値、`[value]` | track の env clip の配置 (`out:`) |

### 3.2 参照の書き方

入力ポートには、相手を次のどちらかで書く。

- 短い形 (文字列): `ノードID` / `ノードID:名前` / `ノードID:名前[番号]`。名前を省くと既定の出力、番号を省くと 0。
  例: `kick`、`kick-fx:audio`、`voices:pitch[2]`。
- 長い形 (表): `{ node: voices, out: pitch, index: 2, ch: value }`。チャンネルを明示するとき (3.3) はこちら。

ノード ID の文字は `a-z`・`0-9`・`_`・`-`・`/` (D13。`/` はただの文字で、意味は持たない)。

### 3.3 チャンネルの解決

入力ポートはチャンネルの組を宣言する (例: エフェクトの `audio` は `[left, right]`、パラメータのポートは `[value]`)。1 つの参照は、ポートのチャンネルごとに次のように解決する。

1. `ch:` を書かないとき: ポートのチャンネル名と同じ名前の、相手のチャンネルにつなぐ (`left` ← `left`、`right` ← `right`、`value` ← `value`)。
   相手にその名前のチャンネルが無ければエラー (3.5)。
2. `ch:` を書いたとき: ポートの全部のチャンネルを、相手の `ch` のチャンネルにつなぐ。
   - モノラルをステレオのポートへ: `{ node: lfo, ch: value }` を `audio` に書くと、`left` と `right` の両方に同じ `value` が入る (決定 5: 明示したときだけ)。
   - ステレオの片方をモノラルのポートへ: `{ node: pad, ch: left }`。
3. ポートのチャンネルを 1 つずつ別の相手につなぐときは、ポート名に `.チャンネル` を付けて書く: `audio.left: a`、`audio.right: { node: b, ch: value }`。
4. `left`/`right` から `value` を自動で作らない。和 (モノにする) が要るときは downmix ノード (4.6) を通す。
5. renderer の入力は `[left, right]` だけ。`value` の出力を `ch:` なしでつなぐとエラー、`ch: value` で両方に入れるのは許す (モノの音を中央に置く)。普通は limiter の出力をつなぐ (4.12)。

### 3.4 1 つの出力を複数に配る

- 許す (ユーザーの仕様)。出力のバッファは書いたノードのもので、読み手は読むだけ。読み手が何本あっても写しは作らない (5.3)。
- 読み手ごとに揃えの遅れ (5.5) が違ってもよい。エンジンは出力ごとに「読み手の中でいちばん大きな揃えの遅れ」ぶんの履歴を持ち、読み手はずらした位置を読む。

### 3.5 エラーになる配線

配線の確定 (描画の開始時、`Renderer::new` に当たる所) で調べ、1 つでもあれば描画しない。
**見つけたものを全部並べて返す** (1 つ直すたびに次が出るのを避ける)。

| エラー | 例 |
|---|---|
| ノード ID の重複・使えない文字・予約語 | `nodes[3]: ID 'bass' は nodes[1] と重複しています` |
| 種類 (`type`) が無い | 今の「unknown variant」と同じく、候補を並べる |
| 参照先のノードが無い | `nodes[5] (bass-comp).in.sidechain: ノード 'kik' がありません (近い名前: kick)` |
| 参照先のセマンティック名が無い | `… 'voices' に出力 'pich' はありません (出力: notes, pitch, gate, velocity)` |
| 番号が範囲の外 | `… 'voices:pitch[4]': 番号は 0〜3 です` |
| 入力ポートの名前が無い | `nodes[5] (bass-comp).in: ポート 'side' はありません (ポート: audio, sidechain)` |
| 型の違い (イベント ↔ 値ストリーム) | `… in.notes: 'kick-fx:audio' は値ストリームです (このポートはイベント)` |
| チャンネルが合わない | `… in.audio: 'lfo' に left・right はありません (value だけ)。モノを両方に入れるなら { node: lfo, ch: value } と書いてください` |
| 1 つのポート (チャンネル) に 2 つ以上 | `audio` と `audio.left` を両方書いた、など (決定 6) |
| ループ (loopback を通らない循環) | `配線が循環しています: a → b → c → a (ループは loopback-send / loopback-receive を通してください)`。循環の道を 1 本示す |
| loopback の不正 | receive の `from:` が loopback-send でない、遅れが下限より小さい (10 章 D10)、運べない型 (10 章 D11) |
| renderer の数・入力 | renderer が無い・2 つ以上 (D15)、renderer に `value` を `ch:` なしで入れた |
| `group:` の不正 | 使えない文字 (ID と同じ規則) |
| 必須のポートがつながっていない | 必須なのは renderer の `audio` と、種類が必須と宣言したポートだけ (10 章 D19) |
| パラメータのポートの不正 | 数値でないパラメータ (`osc`・`voices` など、今オートメーションできないもの) にストリームをつないだ |
| 番号の長さが 1〜65536 の外、出力のバッファがいちばん短いチャンクでも予算を超える | 10 章 D12・5.4 |

エラーの文言の方針 (今の譜面のエラーに合わせる):

- 日本語。先頭に場所 (`nodes[番号] (ID).in.ポート名` のように、譜面の中の道筋と ID の両方)。YAML の構文・型のエラーは今どおり行・列つき (serde-saphyr)。
- 何が悪いか → どう直すか の順。候補がある時 (名前の打ち間違い) は、あるものを並べる。
- 配線に関係しないノード (renderer に届かないノード) はエラーにしない (D19)。
- エラーではなく**警告**にするもの: renderer の直前が limiter でない (4.12)。標準エラーと GUI の下端の赤い行に 1 回出し、描画は続ける。

## 4. ノードの種類

表の「入力」「出力」は ポート名: 型・チャンネル。「値」は値ストリーム、「ev」はイベント。
音源・エフェクトの種類 (`synth`・`drum`・`fm4`・`eq`・`comp`・第三者の `作者/名前` など) は、それぞれが 1 つのノードの種類になる。

### 4.1 track

| | |
|---|---|
| 入力 | なし |
| 出力 | `notes`: ev (notes clip の配置から)。env clip の配置ごとに、`out:` に書いた名前: 値 `[value]` |
| パラメータ | `clips` (配置の並び。今の `Placement` と同じ項目。env clip の配置は `param:` の代わりに `out:`) |

- 音符の作り方 (キーとコードへの追従・`transpose`・`octave`・`follow`・`ahead`・タイとレガート・アウフタクト) は今の `Resolved::events` のまま。
- 同じ `out:` の配置は 1 本のレーンに時刻順につなぐ (今の「同じ `param` は 1 本のレーン」と同じ)。最初の点より前の値は 10 章 D3。
- 音符の無い track (env clip だけ) を置いてよい (今のマスターの `clips` に当たる)。

### 4.2 音源

| | |
|---|---|
| 入力 | `notes`: ev。数値のパラメータごとに、パラメータ名のポート: 値 `[value]` (つないだ時だけ) |
| 出力 | `audio`: 値 `[left, right]` |

- 声の割り当て・奪い方は音源の中 (決定 1)。今の `synth` は「空きの声、無ければ最も古く発音した声を奪う」(`plugins-src/builtin/synth/src/lib.rs` の `note_on`)。
- 乱数の種: 今はトラックの番号から作る (`score.seed` とトラックの位置 `ti`)。配線の後は音源のノードの位置 (`nodes` の並びで何番目の音源か) から同じ式で作る。
  今の譜面を変換した配線で同じ種になるよう、変換は音源のノードをトラックの順に並べる (並びを変えると種が変わる。10.3 の N3)。
- クラップの前打ち (今の `preroll`: 音源の種類を見て、ノートオンを拍より早める) は、音源の遅れの宣言に置き換える (D7)。`clap` の `drum` は前打ちの長さを遅れとして返し、ノートオンは拍の位置で受ける。エンジンの揃え (5.5) でほかの音が同じだけ遅れ、頭を詰めるので拍に揃う。イベントの `pre` と特別扱いは無くなる。

### 4.3 エフェクト

| | |
|---|---|
| 入力 | `audio`: 値 `[left, right]`。種類によって `sidechain`: 値 `[left, right]` (comp)、`triggers`: ev (duck・notepan)。数値のパラメータのポート |
| 出力 | `audio`: 値 `[left, right]` |
| 遅れ | 種類が宣言する (今の `FxSpec::latency` は本体が `oversample: true` を見て 64 サンプルと決めている。配線の後はプラグインが作る時に返す。7.2) |

- 今の `comp` の `source:` (トラック名) は `sidechain` のポートの配線になる。参照するのは今と同じ「相手のトラックの fx 通過後・volume 前」= 相手の最後のエフェクトのノードの出力。
  `source` を省いた comp (自分の入力で検出) は、`sidechain` をつながない。
- `duck`・`notepan` の `source:` は `triggers` のポートの配線になる。`source` を省いた notepan (自分のノート) は、自分の track の `notes` をつなぐ。
  `source` を省いた duck は今「参照しない」(トリガー無し = 何もしない) なので、`triggers` をつながない。
- `source` のパラメータは種類から消える (ポートになる)。

### 4.4 mixer

| | |
|---|---|
| 入力 | `in[0]`〜`in[N-1]`: 値 `[left, right]` (N は入力の数。譜面の `in:` の並びの長さで決まり、固定)。`weight[0]`〜`weight[N-1]`: 値 `[value]` (オートメーション。つないだ時だけ) |
| 出力 | `audio`: 値 `[left, right]` |
| パラメータ | `weights` (長さ N、既定は全部 1) |

- 出力 = Σ `in[i]` × `weight[i]` を **番号の順に** 0 から足す (5.7)。今のマスターの合計 (`render_seg` の「譜面の順に足す」) は weight 1 の mixer で、
  x × 1 = x なので PCM は同じ。
- 合流の禁止 (決定 6) により、2 つ以上の信号を 1 つにするのは必ず mixer。センドの量 (送る側ごと) は weight で書く。
- 入力の遅れはここで揃える (5.5)。
- イベントの合流は別のノード (4.8)。

### 4.5 multiplexer (`mux`)

| | |
|---|---|
| 入力 | `in[0]`〜`in[N-1]`: 値 `[left, right]`、`select`: 値 `[value]` |
| 出力 | `audio`: 値 `[left, right]` |
| パラメータ | `select` (既定 0)、`fade` (切り替えのクロスフェードのサンプル数、既定 0) |

- `select` の値の小数を切り捨てた番号の入力を出す。範囲の外は端に寄せる。`fade` > 0 なら切り替わりを直線で混ぜる。
- 配線を曲の途中で変えない (ユーザーの仕様) 代わりの部品。全部の入力は常に描く (選ばれていない入力も計算する)。

### 4.6 fader・gain・downmix (音量・パン・チャンネルの変換)

| 種類 | 入力 | 出力 | パラメータ | 今の対応 |
|---|---|---|---|---|
| `fader` | `audio`: 値 `[left, right]`、`volume`・`pan`: 値 `[value]` | `audio` | `volume` (1)、`pan` (0) | トラックの `volume`・`pan`。バランス型 (`balance`: L = v × min(1 − pan, 1)、R = v × min(1 + pan, 1)) を制御ブロックの頭で求め、1 サンプルごとに係数 0.004 で追従 (今の `TrackRt::mix`)。追従の初期値は譜面の値 |
| `gain` | `audio`、`gain`: 値 `[value]` | `audio` | `gain` (1)、`snap` (bool) | トラックの `input` (fx の前。0.004 で追従し、差が 1e-4 未満で値に揃える = `snap: true`) とマスターの `volume` (揃えない = `snap: false`) |
| `downmix` | `audio`: 値 `[left, right]` | `audio`: 値 `[value]` | なし | 新規。(left + right) × 0.5 |

- モノの音源をステレオのノードへ入れるのは、配線の `ch: value` で足りる (3.3)。パンの専用のノードは作らない (fader の `pan` がバランス型のパン)。
- 今の `master.volume` の追従 (`master_gain`) は `gain` の `snap: false` で同じ式になる。

### 4.7 声に分けるノード (`voices`)

| | |
|---|---|
| 入力 | `notes`: ev (多声) |
| 出力 | `notes[0..N]`: ev (声ごとの単音)、`pitch[0..N]`・`gate[0..N]`・`velocity[0..N]`: 値 `[value]` |
| パラメータ | `voices` (N、整数) |

- 声ごとの値: `pitch` = 最後に割り当てた音の MIDI 番号 (10 章 D22。ノートオフの後も保つ = リリースの間も同じ高さ)、`gate` = 鳴っている間 1、それ以外 0、
  `velocity` = 最後のノートオンの `vel`。声に一度も割り当てていない間は `pitch` 0・`gate` 0・`velocity` 0。音高なしの打撃 (`midi: None`) は `pitch` を変えない。
- `notes[i]` は声 i に割り当てたノートだけのイベント (単音。`id` は元のまま)。声ごとに単音の音源 (`voices: 1` の synth) を置いてつなげる。
- 割り当てと奪い方 (D21):
  1. ノートオンは、ゲートが閉じている声のうち、閉じてからいちばん時間の経った声へ (同じなら番号の小さい声)。
  2. 全部の声が鳴っていれば、いちばん前に発音した声を奪う。奪った声の `notes[i]` には、前のノートの `NoteOff` を新しい `NoteOn` の直前 (同じサンプル) に出す。
  3. `legato` のノートオンは、ゲートの開いている声があれば同じ声に続ける (単音のレガート・グライドが声ごとの音源で効くように)。
  4. 決定的 (乱数を使わない)。
- 下流がリリースを鳴らしている声を「空き」と見なすので、奪う時はリリースが切れることがある (音源の中の割り当ては音量の包絡を見ているので切れにくい。違いの説明として文書に残す)。

### 4.8 イベントの合流 (`merge`)

| | |
|---|---|
| 入力 | `in[0]`〜`in[N-1]`: ev |
| 出力 | `notes`: ev |

- 時刻順に 1 本にする。同じ時刻は `NoteOn` を先、その中は入力の番号の順。
- `id` の衝突を避けるため、出力の `id` は「入力の番号と元の `id` の組」に振り直す (出現の順に 1 から)。

### 4.9 loopback-send / loopback-receive

| 種類 | 入力 | 出力 | パラメータ |
|---|---|---|---|
| `loopback-send` | `audio`: 値 `[left, right]` | なし | なし |
| `loopback-receive` | なし | `audio`: 値 `[left, right]` | `from` (send のノード ID)、`delay` (サンプル数、下限 10 章 D10) |

- receive の出力 = send の入力を `delay` サンプル遅らせたもの。曲頭から `delay` サンプルの間は 0 (無音)。
- 1 つの send を読む receive は複数あってよい (それぞれの `delay`)。
- 運べるのは値ストリームだけ (D11)。モノを運ぶ形 (`[value]`) も要るなら、種類を 2 つにする (`loopback-send` の `channels: 1`)。
- `delay` はサンプル数 (決定 2)。テンポに合わせた長さ (付点 8 分など) は作曲の側で拍からサンプル数を求めて書く。曲の途中でテンポが変わっても `delay` は変わらない。

### 4.10 lag (純粋な遅れ)

| | |
|---|---|
| 入力 | `audio`: 値 (チャンネルは入力に合わせる) か ev |
| 出力 | `audio` (か `notes`) |
| パラメータ | `samples` |

- 入力をそのサンプル数だけ遅らせる。宣言する遅れは 0 (意図した遅れであって、補正の対象にしない)。
- エンジンが揃えのために入れる遅れ (5.5) と同じ処理。名前はエフェクトの `delay` (テンポ同期のエコー) と区別するため `lag` (今の `TrackRt::lag` と同じ言葉)。

### 4.11 renderer

| | |
|---|---|
| 入力 | `audio`: 値 `[left, right]` (必須) |
| 出力 | なし (PCM) |
| パラメータ | なし |

- 入力の値を**そのまま** PCM にする (D14)。帯域制限もリミッタも掛けない (手前のノードで掛ける。4.12)。
- 入力の遅れ (5.5) だけ曲の頭を詰め、末尾を同じだけ長く描く (今の `head`)。
- 描いた PCM のピーク・0 dBFS を超えたサンプルの数・NaN と無限大の数を数えて、描画の結果のメタデータに載せる (4.12 の検査)。

### 4.12 bandlimit・limiter (帯域制限とリミッタ)

| 種類 | 入力 | 出力 | パラメータ | 遅れ | 今の対応 |
|---|---|---|---|---|---|
| `bandlimit` | `audio`: 値 `[left, right]` | `audio` | なし | 0 | `BandLimit` (20 Hz のハイパスと 20 kHz のローパス。`render_seg` で常に) |
| `limiter` | `audio`: 値 `[left, right]` | `audio` | `ceiling` (dBFS、既定 -1)、`lookahead` (bool、既定 false) | `lookahead: true` なら 271、でなければ 0 | `Limiter`・`LookaheadLimiter` (`master.ceiling`・`master.lookahead`) |

- どちらも普通のノード (D14 = c)。今と同じ計算 (1 サンプルずつ、同じ順番) なので、`master/gain` → `bandlimit` → `limiter` → `renderer` の並びで今の PCM と一致する。
- **置き忘れの扱い** (リミッタの無い譜面では、ピークが天井を超えうる。0 dBFS を超えると WAV や再生で割れる):
  1. **作曲は必ず置く**: Builder の下ろし (8.1) と変換の道具 (8.3) が、`bandlimit` → `limiter` → `renderer` を必ず作る。テスト: 全ジャンル × ダイジェストの曲で、renderer の直前が `limiter`、その直前が `bandlimit` であること (段 3 の合格の条件)。
  2. **配線の確定で警告**: renderer の直前のノードが `limiter` でなければ警告 (3.5)。手で書いた譜面で、わざと素の出力を聴くこともあるのでエラーにはしない。
  3. **描画の後で知らせる**: renderer が数えたピーク・0 dBFS を超えたサンプルの数・NaN と無限大の数を、`render` コマンドの表示 (今もピークと NaN/Inf の数を出している) と GUI の赤い行に出す (超えた時だけ)。
  4. **再生は守られる**: 再生 (DJ のミキサー) は、出力の前に今も `BandLimit` と `Limiter` を常に掛けている (`crates/player/src/dj.rs`) ので、ライブの音は割れない。守られないのは `render` の WAV 書き出し。WAV に書く時は ±1 で切る (`apps/generator/src/main.rs` の `write_wav`)。
  5. NaN・無限大は renderer がその値だけ 0 にし、数を数えて 3 と同じ所で知らせる (N1 = a)。有限の値は ±1 を超えてもそのまま。
- 置くのは renderer の直前 1 か所だけを想定する。複数置いても (例: バスごとのリミッタ) 普通のノードとして動く。

### 4.13 今の作りとの対応

今の 1 トラック (`name: bass`、音源、`fx` が 3 つ、`volume`・`pan`、`input` のオートメーションあり) は、次のノードの列になる (ID の付け方は 6.8。全部 `group: bass`)。

```
bass (track) ─notes→ bass/inst (synth) → bass/input (gain) → bass/fx0 → bass/fx1 → bass/fx2 → bass/fader (fader) → master の in[k]
     └─ env の出力 → 各ノードのパラメータのポート
```

| 今 | ノード |
|---|---|
| トラックの clips | `track` |
| `inst` | 音源のノード |
| `input` のオートメーション | `gain` (`snap: true`)。オートメーションが無いトラックには置かない (掛けても値は 1 で PCM は同じなので、省いてよい) |
| `fx` の列 | エフェクトのノードの直列 |
| `volume`・`pan` | `fader` |
| 全トラックの合計 | `mixer` (ID `master`、weight は全部 1、入力の並びは譜面のトラックの順) |
| `master.fx` | エフェクトのノードの直列 |
| `master.volume` (とそのオートメーション) | `gain` (`snap: false`、ID `master/gain`) |
| `master.clips` (env だけ) | 音符の無い `track` |
| 帯域制限 (常に) | `bandlimit` (`master` のグループ) |
| リミッタ (常に)・`ceiling`・`lookahead` | `limiter` (`master` のグループ) |
| 出力 | `renderer` (`master` のグループ) |
| サイドチェイン (`comp` の `source`) | 相手の最後のエフェクト (エフェクトが無ければ音源) の `audio` → `sidechain` |
| `duck`・`notepan` の `source` | 相手の `track` の `notes` → `triggers` |
| チェーンの遅れの揃え (`lag` の輪、`head`) | エンジンの自動の揃え (5.5) |

## 5. 実行の規則

### 5.1 配線の確定

- `Renderer::new` に当たる所で、譜面のノードを作り、参照を全部解決し (3 章)、順序 (5.2) と揃えの遅れ (5.5) を決める。
- 曲の途中で配線は変わらない。ノードの数・ポートの数・番号の長さ・遅れも変わらない。
- renderer から逆にたどって届かないノードは作らない (10 章 D19)。

### 5.2 順序づけ

- ループバックの辺 (send → receive) を除いた配線は、循環の無い有向グラフでなければならない (循環はエラー、3.5)。
- ループバックの辺を戻すと循環ができる部分 (強連結成分。以下「ループの部分」) は、ひとまとまりで回す (5.6)。
- ノードの並び (譜面の `nodes` の順) は PCM に影響しない (5.7)。

### 5.3 並列

- チャンクごとに、入力が全部描き終わったノードから、空いたスレッドで描く (今のトラック単位の「段」より細かい)。
- 出力のバッファはチャンクの間、書いたノードだけが書き、読み手は読むだけ。読み手が複数でも写しを作らない (3.4)。
- ループの部分はひとまとまりの仕事として 1 つのスレッドで回す (中は順番が決まっているため)。
- スレッド数は今の `set_threads` と同じ扱い (呼び出し側も 1 本として働く、同時に描けるノードの数より多くは立てない)。

### 5.4 チャンクの大きさに音が依存しないこと

- 制御ブロックの区切りは、曲頭からの決まった位置で 32 の倍数 (段 1a までは描画の位置 (詰める前)。段 1b から、遅れのあるノードは音楽の時刻に揃える: 入力の遅れ L のノードの制御ブロックの頭は、音楽の時刻で 32 の倍数の所。N4 = a。L は 32 の倍数に切り上げる)。どの大きさのチャンク・ブロックで呼んでも、`Ctx` とパラメータの値を渡す位置は同じ。
- ノード (プラグイン) は今の SDK の約束のまま「入力が同じなら、呼び出しの区切り方に関係なく同じ出力」。
- エンジンのチャンクは今の `SEG` と同じ長さで回す。ブロックはその中で `MAX_BLOCK` ごと。ループの部分は `MAX_BLOCK` (以下) ごと (5.6)。
- **チャンクの自動調整** (2026-12-19。D12 の撤廃): 配線の確定 (`Graph::with_budget`) で、出力のバッファの合計 (全部の出力のチャンネル × チャンクの長さ × 4 バイト。
  揃えの `Lag`・チャンネルの付け替えのノードも含む) を見積もり、予算を超えるならチャンクを予算に入る `MAX_BLOCK` の倍数まで短くする。
  - 予算はネイティブ 128 MiB、Web 版 (wasm32) 32 MiB。今の曲の配線は出力が百数十チャンネル (`SEG` で数 MiB) なので、どの曲も `SEG` のまま。
    予算に掛かるのは、シンセを分けて声 × ユニゾンの幅の出力を持つトラックが何十も並ぶような配線だけ (ネイティブで `SEG` のまま 4096 チャンネルまで)。
    Web 版はブラウザのタブのメモリが先に効き、1 スレッドで並列の得も無いので小さくした。
  - 下限は `MAX_BLOCK` (制御ブロックの頭が `MAX_BLOCK` の区切りと重なる決まりと、ループの部分の区切り (5.6) に合わせる)。
    `MAX_BLOCK` でも予算を超える (ネイティブで 13 万チャンネル超) ならエラー。そこまでの幅は書き間違いと見なす (警告で続けると、ブラウザではタブごと落ちうる)。
  - チャンクの長さで音は変わらないので、自動調整で PCM は変わらない (検査は下)。
  - 番号の長さの上限 (SDK の `MAX_COUNT`) は 64 から 65536 にした。設計の上の上限ではなく、`voices: 4000000000` のような桁違いの値が、
    予算の検査 (ノードを作った後) より前に大きく確保するのを止めるだけ。値 1 チャンネルの WASM の中の置き場は `MAX_BLOCK` × 4 = 1 KiB なので、
    1 インスタンスのメモリの上限 64 MiB に入るのがちょうど 65536 チャンネル。`voices`・`merge`・`mux` の入力の数も同じ値 (どれも番号の数で、
    ノードの中に番号の数で決まる上限が無いため。mux の `select` は f32 だが 2^24 まで整数を正しく表せるので足りる)。
    WASM のイベントの欄 (1 ブロック 512 個) は番号ではなくノートの数で決まるので、そのまま。
- テスト: チャンクの大きさを変えた描画 (`SEG` を小さくしたもの、ループの部分の区切りを変えたもの) と、スレッド数を変えた描画の PCM が、全部ビット一致すること。
  自動調整は `graph::tests::wide_ports_shrink_chunk` (入力・出力 400 チャンネルのノード。予算を変えてチャンクが短くなり、PCM が同じ。下限でも超えるとエラー) と
  `render::tests::plugin_node_outputs_by_index` (見本の WASM のノード `example/basic/split` の `copies: 200` = 出力 401 チャンネル。
  WASM の中の置き場・エンジンのバッファ・予算を小さくしたときのチャンクの長さと PCM)。

### 5.5 遅れの自動の補正

各ノードは作られた時に遅れ (サンプル数、0 以上の整数、曲の途中で変わらない) を宣言する (決定 3)。エンジンはノードの出力ごとに「曲の時刻に対する遅れ」を決める。

1. `track` の出力の遅れは 0。
2. ノードの出力の遅れ = 入力の遅れの最大 + そのノードの宣言の遅れ。
3. **合流点で揃える**: 入力が 2 つ以上あるノード (mixer、`sidechain` つきの comp、`triggers` つきの duck、mux、パラメータのポートにストリームがつながったノードなど) は、
   入力の遅れの最大に合わせて、ほかの入力を遅らせて読む (辺ごとの `lag`)。
   - 値ストリームは履歴をずらして読む (3.4)。
   - イベントは時刻をそのサンプル数だけ後ろへずらす (チャンクをまたいだ分は次のチャンクへ持ち越す)。
   - パラメータのポートも揃える (オートメーションの値は、揃えた後の音に対して譜面どおりの位置で変わる)。
4. **renderer の手前で詰める**: renderer の入力の遅れ L だけ、描いた頭を捨て、末尾を同じだけ長く描く (今の `head`)。拍の位置は譜面どおりになる。
   先読みのリミッタの遅れ (271 サンプル) も limiter のノードの宣言として L に入る (今の `head` = トラックの遅れの最大 + マスターの fx の遅れ + 先読みの遅れ と同じ値)。
5. **ループの中は揃えない** (決定 3): ループの部分の中の辺には揃えの遅れを入れない。ループの部分は 1 つの箱と見なし、
   外から入る辺だけを、外から入る辺の遅れの最大に揃える。ループの部分から出る出力の遅れは、その最大とする
   (ループの中のノードが宣言した遅れは補正に数えず、帰還の音がそのぶん遅れて聞こえる。10 章 D9)。
6. イベントの流れの遅れ: イベントを受けて音を出すノード (音源) の出力の遅れは、イベントの入力の遅れ + 宣言の遅れ。イベントを出すノード (voices・merge) は 0 を足す。

今との違い: 今はトラックの「fx 通過後・volume 前」の信号を、遅れを揃えずにサイドチェインに使い、duck のトリガーは曲の絶対位置で比べている。
遅れのあるトラック (`oversample: true` の歪み) がサイドチェインの検出元か掛かる側にあると、規則 3 で揃うぶん PCM が変わる (10 章 D8)。

### 5.6 ループバックの回し方

- ループの部分 (5.2) は、チャンクの中を `MAX_BLOCK` ごとの区切りで、部分の中の順番 (ループバックの辺を除いた並び) に回す。
  区切りの長さはループの中の loopback の `delay` の最小以下 (決定 2)。下限は `MAX_BLOCK` (D10) なので、区切りは常に `MAX_BLOCK` で済む。
- receive は、区切り [t, t + n) で send の入力の [t − delay, t − delay + n) を読む。delay ≥ n なので、それは前の区切りまでに描き終えている。
- send の入力の履歴は `delay` + 区切りの長さ ぶんの輪に持つ。初期値は 0 (曲頭から `delay` の間、receive は無音)。
- ループの部分の外のノードは、今までどおりチャンク単位。ループの部分の出力を読むノードは、部分のチャンクが描き終わるのを待つ。
- 結果はチャンクの大きさに依存しない (区切りは曲頭からの絶対位置で決まり、5.4 の約束でノードは区切り方に依存しない)。

### 5.7 決定性

- 同じ譜面・同じ機械なら、スレッド数・チャンクの大きさに関係なく PCM はビット一致 (今の `threads_do_not_change_pcm` を配線にも広げる)。
- 足し算の順番は配線で決まる: mixer は入力の番号の順に 0 から足す。ノードの描かれる順番 (スレッドの都合) で変わる所は無い。
- 乱数の種は譜面だけで決まる (音源のノードの種は 4.2)。
- 機械が違えば、今と同じく sin・exp などの数学ライブラリの差で一致しない (docs/development.md「非正規化数の対策」)。

### 5.8 余韻 (曲の終わり)

- 曲の長さは今と同じく `bars` で決まり、renderer は `total_frames` ちょうどで終わる。最終小節のリバーブ・ディレイ・ループバックの余韻は切れる
  (アウトロで鳴らし終える前提。docs/score_format.md「既知の制限」)。
- 内部では、詰める分 (5.5 の 4) だけ長く描く。ループバックの帰還はそこで止まる。
- 余韻を足す (曲の後ろに尾を描く) かは 10 章 D23。

## 6. 譜面 (YAML) の新しい形

### 6.1 全体

- 先頭の項目 (`title`・`genre`・`seed`・`mood`・`bars`・`tempo`・`meter`・`key`・`chords`・`sections`・`clips`) は今のまま。
- `tracks:` と `master:` は無くなり、`nodes:` (ノードの並び) になる。古い形 (`tracks:` の `fx:` の列など) は読まない (決定 7)。古い形を読んだ時は、変換の道具 (8.3) を案内するエラーにする。
- 1 つのノード = 1 つの表: `id`・`group` (6.8)・`type`・その種類のパラメータ (今の `{ type: eq, hp: 200 }` と同じく平らに)・`in:` (信号の入力ポート)・`auto:` (パラメータのポート)。
  - `in:` と `auto:` を分けるのは、パラメータ名と入力ポート名がぶつからないようにするため (`audio` という名前のパラメータがあっても困らない)。
- 書き出しは今と同じく、既定値のパラメータを省き、1 ノードを読みやすい行数に収める。

### 6.2 省略の規則

省略記法 (古い形の言い換え) は置かない (決定 7)。置くのは、次の「書かなければ既定」だけ。

- 参照の名前を省くと既定の出力、番号を省くと 0 (3.2)。
- `ch:` を省くとポートのチャンネル名に合わせる (3.3)。
- パラメータを省くと種類の既定値 (今と同じ)。
- つながない入力ポートは、音声なら無音、パラメータなら書いた値 (D19)。
- `group:` を省くと、そのノードの ID がグループになる (10.3 の N2)。
- **しない省略**: 「音源 → エフェクトの列 → fader → マスター」を 1 行で書く記法、`tracks:` の形、`fx:` の列、`master:` の形。これらは作曲のコードの助け (8.1) と変換の道具 (8.3) で扱う。

### 6.3 例 1: 単純な 1 トラック

```yaml
bars: 8
tempo: [{ at: 1, bpm: 128 }]
key: [{ at: 1, root: A, scale: minor }]
clips:
  lead_a: { notes: "1 3 5 8 | 7 5 3 2" }
nodes:
  - { id: lead, group: lead, type: track, clips: [{ clip: lead_a, at: 1, loop: 8 }] }
  - { id: lead-inst, group: lead, type: synth, preset: supersaw, in: { notes: lead } }
  - { id: lead-fx0, group: lead, type: eq, hp: 200, in: { audio: lead-inst } }
  - { id: lead-fader, group: lead, type: fader, volume: 0.5, pan: -0.2, in: { audio: lead-fx0 } }
  - { id: band, group: master, type: bandlimit, in: { audio: lead-fader } }
  - { id: limit, group: master, type: limiter, ceiling: -1, in: { audio: band } }
  - { id: out, group: master, type: renderer, in: { audio: limit } }
```

- mixer は入力が 1 つなら要らない (合流が無い)。
- `bandlimit` → `limiter` → `renderer` は手で書く (D14。作曲と変換は必ず置く。書き忘れると警告、4.12)。
- `group:` はダイジェストと計測の単位 (6.8)。ID の `-` や `/` に意味は無い。

### 6.4 例 2: 共有のリバーブへのセンド

リードとパッドの fader の後 (ポストフェーダー) から、1 つのリバーブへ送る。

```yaml
nodes:
  # … lead-inst → lead-fader、pad-inst → pad-fader (例 1 と同じ形) …
  - id: verb-in
    group: verb
    type: mixer
    weights: [0.3, 0.5]              # センドの量 (リード 0.3、パッド 0.5)
    in: [lead-fader, pad-fader]      # 1 つの出力を master と verb-in の両方に配る (3.4)
  - { id: verb-fx0, group: verb, type: reverb, size: 0.8, mix: 1, dry: 0, in: { audio: verb-in } }
  - { id: verb-fader, group: verb, type: fader, volume: 1, in: { audio: verb-fx0 } }
  - id: master
    group: master
    type: mixer
    in: [lead-fader, pad-fader, verb-fader]
  - { id: band, group: master, type: bandlimit, in: { audio: master } }
  - { id: limit, group: master, type: limiter, in: { audio: band } }
  - { id: out, group: master, type: renderer, in: { audio: limit } }
```

- `in:` の並び (`[a, b, …]`) は mixer の `in[0]`, `in[1]`, … の短い書き方 (入力の数 = 並びの長さで固定)。
- プリフェーダーにしたいときは `lead-fx0` (fader の前) を `verb-in` へつなぐ。
- センドの量をオートメーションするときは `auto: { weight[0]: lead:send }` (`lead` の track の env の配置に `out: send` を書く)。

### 6.5 例 3: キックでベースをダッキング

comp (信号で検出) と duck (ノートの頭で下げる) の両方の例。

```yaml
nodes:
  - { id: kick, group: kick, type: track, clips: [{ clip: four, at: 1, loop: 16 }] }
  - { id: kick-inst, group: kick, type: drum, kind: kick, in: { notes: kick } }
  - { id: kick-fader, group: kick, type: fader, volume: 0.9, in: { audio: kick-inst } }

  - { id: bass, group: bass, type: track, clips: [{ clip: offbass, at: 1, loop: 16, follow: root, octave: -2 }] }
  - { id: bass-inst, group: bass, type: synth, preset: reese, in: { notes: bass } }
  - id: bass-fx0
    group: bass
    type: comp
    threshold: -11
    ratio: 8
    attack: 1
    release: 150
    in: { audio: bass-inst, sidechain: kick-inst }   # キックの音源の出力で検出 (今の source: kick)
  - { id: bass-fader, group: bass, type: fader, volume: 0.4, in: { audio: bass-fx0 } }

  - { id: pad, group: pad, type: track, clips: [{ clip: pad_a, at: 1, loop: 4, follow: chord_near }] }
  - { id: pad-inst, group: pad, type: synth, preset: warm_pad, in: { notes: pad } }
  - { id: pad-fx0, group: pad, type: duck, depth: 0.6, release: 0.5, in: { audio: pad-inst, triggers: kick } }  # キックのノートの頭
  - { id: pad-fader, group: pad, type: fader, volume: 0.3, in: { audio: pad-fx0 } }

  - { id: master, group: master, type: mixer, in: [kick-fader, bass-fader, pad-fader] }
  - { id: band, group: master, type: bandlimit, in: { audio: master } }
  - { id: limit, group: master, type: limiter, in: { audio: band } }
  - { id: out, group: master, type: renderer, in: { audio: limit } }
```

聞こえないゴーストキックで揺らす技 (今は「source の volume を 0 にしても検出は効く」) は、キックの音源をどの mixer にもつながず `sidechain` にだけつなぐ形で書ける。

### 6.6 例 4: 声に分けて、声ごとにフィルタ

和音のパッドを 3 声に分け、声ごとに単音のシンセとフィルタを置き、フィルタの開き具合を声ごとに変える。

```yaml
nodes:
  - id: pad
    group: pad
    type: track
    clips:
      - { clip: pad_a, at: 1, loop: 8, follow: chord_near }
      - { clip: open, at: 1, out: cutoff }        # env clip → 値ストリーム 'cutoff'
  - { id: pad-voices, group: pad, type: voices, voices: 3, in: { notes: pad } }

  - { id: pad-v0, group: pad, type: synth, preset: warm_pad, voices: 1, in: { notes: "pad-voices:notes[0]" } }
  - { id: pad-v1, group: pad, type: synth, preset: warm_pad, voices: 1, in: { notes: "pad-voices:notes[1]" } }
  - { id: pad-v2, group: pad, type: synth, preset: warm_pad, voices: 1, in: { notes: "pad-voices:notes[2]" } }
  - { id: pad-f0, group: pad, type: filter, mode: lp, cutoff: 800,  in: { audio: pad-v0 }, auto: { cutoff: "pad:cutoff" } }
  - { id: pad-f1, group: pad, type: filter, mode: lp, cutoff: 1600, in: { audio: pad-v1 } }
  - { id: pad-f2, group: pad, type: filter, mode: lp, cutoff: 3200, in: { audio: pad-v2 } }
  - { id: pad-mix, group: pad, type: mixer, in: [pad-f0, pad-f1, pad-f2] }
  - { id: pad-fader, group: pad, type: fader, volume: 0.3, in: { audio: pad-mix } }
  # … master → band → limit → out (例 1 と同じ) …
```

声の高さで変えるなら、`pad-voices:pitch[i]` を音高からカットオフを作るノード (第三者か将来の組み込み) を通して `auto: { cutoff: … }` につなぐ。

### 6.7 例 5: ループバックのディレイ (帰還路にフィルタ)

帰還のたびに暗くなるエコー。帰還路の中のフィルタ・減衰は普通のノード。

```yaml
nodes:
  # … lead-inst → lead-fx0 (eq) …
  - id: echo-sum
    group: echo
    type: mixer
    in: [lead-fx0, echo-back]            # ドライ + 帰ってきた音
  - { id: echo-dark, group: echo, type: filter, mode: lp, cutoff: 3000, in: { audio: echo-sum } }
  - { id: echo-fb, group: echo, type: gain, gain: 0.45, in: { audio: echo-dark } }
  - { id: echo-send, group: echo, type: loopback-send, in: { audio: echo-fb } }
  - { id: echo-back, group: echo, type: loopback-receive, from: echo-send, delay: 16875 }   # 128 bpm の付点 8 分 (0.75 拍) = 48000 × 60 / 128 × 0.75
  - { id: lead-fader, group: lead, type: fader, volume: 0.5, in: { audio: echo-sum } }
```

- 循環 `echo-sum → echo-dark → echo-fb → echo-send ⇢ echo-back → echo-sum` は loopback を通るので許す。`echo-sum`・`echo-dark`・`echo-fb` がループの部分 (5.6)。
- `lead-fx0` の遅れが 0 でなくても、ループの部分の入口で揃うだけで、帰還の音の遅れには足されない (5.5 の 5)。

### 6.8 ノード ID とグループの付け方

- ID は譜面の中で一意。文字は `a-z`・`0-9`・`_`・`-`・`/` (D13)。どの文字も特別な意味を持たない (区切りとして解釈しない)。clip 名とは別の名前空間。予約語は無し。
- `group:` はノードごとの項目 (D13)。文字は ID と同じ規則。省くと ID がグループ (10.3 の N2)。配線の解決には使わない。
- 役割の項目は置かない。グループの中の役割は種類 (`type`) と配線で分かる。作曲の `Hooks::finish` は下ろす前のまとまりを触るので (8.1)、譜面の中で「このグループの fader」を探す必要が無い。
- 作曲と変換が出す ID (決まりではなく、読みやすさのための慣習): `bass` (track)、`bass/inst`、`bass/input`、`bass/fx0`〜、`bass/fader` (全部 `group: bass`)、
  `master`・`master/fx0`〜・`master/gain`・`master/band`・`master/limit`・`out` (全部 `group: master`)。今のトラック名は `/` を含まないので、重ならない。
- グループはダイジェスト (9.3) と計測 (ステム: グループごとの寄与) の単位。

## 7. プラグインの受け渡し (SDK・WASM の ABI) の変更

### 7.1 いまの形 (確かめた事実)

- SDK (`crates/sdk/src/lib.rs`): エフェクトは `EffectKind` (`name`・`params`・`source`・`create(p, sr, triggers)`) と `Effect` (`set`・`control`・`process(l, r, sc, ctx)`・`run(l, r, sc, ev)`)。
  音源は `InstrumentKind` (`create(p, sr, seed)`) と `Instrument` (`note_on(id, midi, vel, legato, len, pre)`・`note_off`・`set`・`control`・`render(l, r)`・`run(l, r, ev)`)。
  入出力はどちらもステレオ 1 組 (+ エフェクトのサイドチェイン 1 組) に固定。出来事は `BlockEvent` (`Set`・`Control`・`NoteOn`・`NoteOff`)。
- オシレータ (`OscKind`・`Osc`・`OscIn`) はライブラリの形として SDK に残っているが、登録簿からは外してあり、譜面からは使えない (docs/plugins.md の「オシレータの第三者向けの道」)。
- WASM の ABI (`crates/sdk/src/guest.rs`・`crates/core/src/wasm.rs`): io の領域は音声 4 本 (l、r、sc の l、sc の r。各 `MAX_BLOCK`) と出来事の欄 (`MAX_EVENTS` = 512 個)。
  本体は描画で `ibgm_run(n, flags, nev)` だけを呼ぶ。マニフェストは `sdk`・`effect <名前> <none|signal|notes|notes_self>`・`instrument <名前>`・`param …` の行。
  1 インスタンスに実行時のものは 1 つ。
- 遅れ: プラグインに宣言の口は無い。本体が `FxSpec::latency` で「パラメータ `oversample` が true なら 64」と決めている。

### 7.2 ノードの形

SDK に、複数の入出力ポートを宣言するノードの形を足す。

```rust
/// ポートの型
pub enum PortType { Value { channels: Channels }, Events }
pub enum Channels { Stereo, Mono }

/// 入力ポート・出力の宣言 (マニフェストの 1 行に当たる)
pub struct PortDesc { pub name: &'static str, pub ty: PortType, pub count: Count, pub required: bool }
/// 番号の長さ: 固定か、整数のパラメータで決まる (声の数など)
pub enum Count { Fixed(u32), Param(&'static str) }

pub trait NodeKind: Send + Sync {
    fn name(&self) -> &str;
    fn params(&self) -> &[ParamDesc];
    fn inputs(&self) -> &[PortDesc];
    fn outputs(&self) -> &[PortDesc];
    /// 作る。遅れ (サンプル数) も返す (曲の途中で変わらない)
    fn create(&self, p: &ParamMap, sr: f32, seed: u32) -> Result<(Box<dyn Node>, u32), String>;
}

pub trait Node: Send {
    fn set(&mut self, index: usize, v: f32);
    fn control(&mut self, _ctx: &Ctx) {}
    /// 1 ブロック (MAX_BLOCK 以下) を描く。io は宣言の並びの入力 (読むだけ) と出力 (書く) のバッファ、入力のイベント、出力のイベントの置き場
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]);
}
```

- パラメータは今と同じ `ParamDesc` の並び。数値 (`Param::Num`) のパラメータは、宣言しなくても自動でパラメータのポートになる (10 章 D1)。
  本体はストリームの制御ブロックの頭の値を、今と同じ `set` で渡す (プラグインの書き方は変わらない)。
- `Source` と `create` の `triggers` は無くなる (`sidechain`・`triggers` は入力ポートとして宣言する)。
- 遅れは `create` が返す (今の `oversample` の特別扱いをやめ、`drive`・`hardclip` が自分で 64 を返す)。
- 出力の検査 (`GUARD_LIMIT`) は、今と同じく組み込みでない種類だけ、出力ごとに。

### 7.3 今の `Effect`・`Instrument` との関係

- 「単純なエフェクト」(`audio` を受けて `audio` を出す。任意で `sidechain` か `triggers` を 1 本) と「単純な音源」(`notes` を受けて `audio` を出す) は、
  今の `Effect`・`Instrument` の形を SDK に残し、本体が `Node` に包む (D24)。組み込み 21 個の大半と第三者の見本 (`fx-gain`) はこれで済む。
  - DJ のミキサーも今どおり `Effect` を直に使える (範囲の外を触らない)。
  - duck・notepan は `triggers` を作る時の全部の並びではなく、ブロックごとのイベントで受け取る形に書き直す (使っているのは過去のトリガーだけなので、出る音は同じ。今は曲の絶対位置 `ctx.frame` と比べている)。
  - comp の `sc` は `sidechain` のポートになるだけ。
- 複数の入出力が要るもの (声に分けるノード、将来のオシレータのノード、M/S の分解など) だけ `NodeKind` で書く。

WASM の ABI:

- マニフェストに `node <名前>`・`in <名前> <value2|value1|events> <番号の長さ|param:名前> [required]`・`out …` の行を足す。
  `effect`・`instrument` の行は「単純な形」として残す (本体が包む)。`effect` の行の `signal|notes|notes_self` は `in sidechain …`・`in triggers …` に読み替える。
- io の領域は固定の大きさから、「宣言したポートのチャンネルの合計 × `MAX_BLOCK`」を `create` の後に確保する形にする (上限は 10 章 D12。撤廃済み)。
  出来事の欄は入力と出力の 2 つにする (出力のイベントは、ノードが出したものを本体が読む)。
- `ibgm_create` は遅れも返す。`ibgm_run` は今と同じく 1 ブロック 1 回。
- SDK の版の minor を上げる (0.x の間は minor の違いが破壊的変更。今の決まり)。古い版の WASM は読み込みのエラー (今の `same_minor` の検査のまま)。

### 7.4 オシレータのプラグインとの関係

メモの方針 (2026-12-14、docs/plugins.md の「未実装の案」): オシレータのプラグインは「バッファで受け渡す」形の 1 本に統一し、
入力は役割を宣言した列の並び (音の高さ・変調・外から来る音)、波形表を 1 回渡す別の入口は作らない。

- この方針は、ノードの形 (7.2) の特別な場合になる: オシレータ = 入力ポート `inc` (位相の増分、番号 = 声 × ユニゾン)・`duty`・`fm` など、出力 `audio[声]` のノード。
  「役割を宣言した列」がそのままセマンティック名と番号になる。**オシレータ専用の ABI は作らない** (入口を 1 本に保つ方針と同じ考え)。
- 残る問題は、組み込みの `synth` の中 (包絡・フィルタ・ユニゾン) にオシレータのノードを差し込む形。`synth` を「制御を作るノード」と「フィルタ・音量を掛けるノード」に分けるかは、
  この文書では決めない (10 章 D26)。配線の上では、声に分けるノード + オシレータのノード + フィルタ + (将来の) 包絡のノード で、シンセを組み立てることもできる。

## 8. 作曲のコードの移行

### 8.1 Builder の組み立ての助け

今の作曲 (`crates/compose-std/src/compose.rs` の `Builder`) は `Track` を並べ、`sound.rs` の `master_fx()` がマスターの列を返し、
ジャンルの `Hooks::finish(&mut Score, &Plan)` が描く前の譜面を直に書き換える (例: eurobeat・uplifting は全部の `drive` を `oversample: true` にし、マスターを先読みのリミッタにする)。
数えた量: `.track(` の呼び出しが 313 か所、`fx` を直に触る行が約 145 (`crates/genres`・`crates/compose-std`)。

決定 (D18 = a): **Builder の中では今の `Track` に近い「ストリップ」を組み、最後に配線へ下ろす**。

```rust
// 今の Builder::track と同じ引数。中では Strip { name, inst, fx: Vec<FxSpec>, volume, pan, … } を積む
b.track("bass", inst, 0.4, 0.0, vec![drive, eq, sidechain_from("kick", …)], def);

// 下ろす (Builder::finish の最後)。ストリップごとに track → inst → (input) → fx… → fader を作り、master の mixer へ
let graph: Vec<Node> = b.lower();
```

- 「音源 → エフェクトの列 → 音量 → パン → マスター」の 1 行 = 今の `b.track(…)` のまま。313 か所の書き換えは要らない。
- サイドチェイン: ストリップの comp に「相手のストリップの名前」を持たせ、下ろす時に `sidechain` の配線にする (今の `source:` の文字列と同じ役)。duck・notepan も同じ。
- `Hooks::finish` は、下ろす前のストリップを触る形に変える (`fn(&mut Draft, &Plan)`。`Draft` = 先頭の項目 + ストリップ + マスターのストリップ)。中身の書き換えは型の名前程度。
- 新しい機能 (センド・声ごとの処理・ループバック) は、ストリップの外に配線を足す API で書く:

```rust
b.send("lead", "verb", 0.3);          // lead の fader の後から、共有のリバーブのストリップ 'verb' へ (無ければ作る)
b.bus("verb", vec![reverb], 1.0);     // 入力が mixer のストリップ (音源の代わり)
b.node(Node { id: "pad/voices".into(), … }); // 生のノード (例 4・5 の形)
```

- これは作曲のコードの助けで、譜面の省略記法ではない (YAML には配線だけが出る)。決定 7 との関係は D18。
- 下ろす処理は、マスターのまとまりの後ろに **必ず** `bandlimit` → `limiter` → `renderer` を置く (D14。今の「帯域制限とリミッタは譜面に依らず常に」を作曲の側で守る)。`limiter` の `ceiling`・`lookahead` は今の `master.ceiling`・`master.lookahead` から写す。
- 下ろした全部のノードに `group:` を付ける (まとまりの名前 = 今のトラック名。マスターは `master`)。

### 8.2 lead_layers・センド・ダッキングの今の作り方

- 主旋律の層 (`sound/lead_layers.rs`): lead の音符を写した別トラック (`lead_*`) を作る。ストリップのままで今と同じ譜面になる。
  配線の後は、層が lead の `track` の `notes` を共有する (1 つの出力を複数に配る) 形にもできるが、音符の写し方 (オクターブ・ドロップだけ) が層ごとに違うので、移行の段では変えない。
- センド: 今は無い (`chains.rs` の `send` は、トラックのリバーブ・ディレイの `mix` に掛ける倍率)。残響の共有の段 (9 章の段 7) で `b.send` に置き換える。
- ダッキング: `sound.rs` の `sidechain_from(source, …)` (comp) と `duck(source, …)`。8.1 のとおり、ストリップの中の参照として残し、下ろす時に配線にする。

### 8.3 保存済みの譜面・`examples/` の変換

- 変換は、古い形の譜面を読み、8.1 と同じ「下ろす」処理で配線にする。**作曲の下ろしと変換は同じコード** (古い `Track`・`Master` の型は、作曲のまとまり `Draft` として残す。10.3 の N8)。
- 道具は本体のコマンドにする (D17): `infinity-bgm-cli convert old.yaml -o new.yaml` (複数のファイル・フォルダも)。保存先の譜面 (`--save-dir`) は利用者の手元にあり、リポジトリの xtask では届かないため。
- 古い形を `render`・`play`・`--after` で読むと、「古い形の譜面です。`infinity-bgm-cli convert …` で変換してください」というエラーにする。
- 再開 (`resume`) の状態は保存した譜面のパスを持つ (`ResumeState::score`)。古い形だと読めない。読めない時は「前回の曲を読めないので新しい曲から始めます」と出して新しい曲から始める (段 3 で確かめた。古い形も同じ動き)。
- `examples/` (YAML 21 個) と `tests/fixtures/` (4 個) は道具で一度に変換してコミットする。テスト用の譜面は「変更しない前提」(docs/development.md) だが、
  決定 7 で形が変わるので、**PCM が変換の前と一致すること**を条件に変換する (9 章の段 3)。


## 9. 段階の計画

### 9.1 共通の決まり

- 各段は作業ブランチで作り、合格の条件を満たしたら main へ (1 段 = 1 回の取り込み。大きい段は中で分けてよい)。
- **PCM の基準**: 段に入る前の main のバイナリで `scripts/baseline.sh snapshot` を取り、段の終わりに `compare` する (docs/plugins.md 4.2)。
  ほかの作業が main に入って音が変わったら、基準を取り直す (rebase の後に、rebase 先の main のバイナリで snapshot)。
- 時間や負荷に効く段 (1a・2・4・6) は、前後を同じ機械で `bench` で測って比べる (数値は文書に書かない。会話で報告)。
- 「流すテスト」は触った領域だけ。全テストは main へ入れる前に 1 回 (docs/development.md・統括の決まり)。

### 9.2 段の一覧

#### 段 1a: エンジンを配線に (譜面の形は今のまま)

- 中身: 配線のエンジン (5 章)。今の `Score` を内部で配線に下ろし (4.13 の対応)、`Renderer::new` はそれで描く。
  ノードは track・音源とエフェクト (今の `Fx`・`InstrumentRt` を包む)・mixer・fader・gain・lag・bandlimit・limiter・renderer。
  揃えの規則は**今と同じ結果になる形**にする: サイドチェイン・トリガーの入力は揃えない、前打ちは今のイベントを早める方式、`Ctx` と制御ブロックは描画の位置 (N4 は 1b)。
- 触るファイル: `crates/core/src/render.rs` (描画の入口・`Renderer` の公開の面はそのまま)、新しい `crates/core/src/graph.rs` (エンジン・ノード) と `crates/core/src/lower.rs` (今の `Score` → 配線)、
  `crates/core/src/fx.rs` (`BandLimit`・`Limiter`・`LookaheadLimiter` をノードから呼べるように。計算は変えない)、`crates/core/src/lib.rs`。
- 合格の条件:
  - `scripts/baseline.sh compare` が「一致」(examples・fixtures・生成の譜面と WAV・`mix`)。
  - 既存の `ibgm-core` のテストが全部通る (`threads_do_not_change_pcm`・`latency_keeps_beats_in_place`・`duck_follows_source_track`・`sidechain_comp_uses_source_track_signal`・`lookahead_limiter_from_score`・`showcase_is_deterministic_and_sane` など)。
  - 新しいテスト: チャンクの大きさ (`SEG`) を変えた描画のビット一致、スレッド数 1・2・4 のビット一致、配線の確定のエラー (循環など、内部の API で作った配線で)。
  - 計測用の `render_stems` が今と同じ値を返す (グループ = トラック)。
  - D3 (env の最初の点より前も譜面の値を `set` で送る) で PCM が変わらないこと。変わったら、その間は送らない形 (D3 の b) に切り替えて報告する。
- 流すテスト: `cargo test --release -p ibgm-core`、`IBGM_TEST_JOBS=3 cargo test --release -p ibgm-player -- --test-threads=3` (DJ・エンジンが `Renderer` を使う)、baseline の compare、`bench` の前後。
- 実装の記録 (2026-12-18):
  - 「揃えない入力」は入力ポートの宣言の `align: false` で表す (サイドチェイン・パラメータのポート)。揃える入力 (音の主の入力と mixer の入力) の遅れの最大 + 宣言の遅れが出力の遅れ。段 1b で全部の入力を揃える。
  - 揃えの遅れは、3.4 の「履歴をずらして読む」ではなく、エンジンが辺に lag のノード (`<ID>/lag:<ポート>`) を挟んで入れる (写しが 1 つ増えるだけで、読み手ごとに違う遅れも扱える)。
  - D3 は a のまま (env の最初の点より前も、つなぐ先のパラメータの譜面の値を送る) で PCM が変わらなかった。
  - N1: renderer は NaN・無限大を 0 にして数え、`render` コマンドの `NaN/Inf` の表示はその数を出す (GUI の赤い行は段 2 で入れた)。
  - 段 1a に入れなかったもの (使う所が無いので、譜面の YAML と一緒に段 2 で入れる): セマンティック内番号、`ch:` の明示、`group:`、届かないノードの除外、mixer の `weights`、警告。
    ノード ID は 6.8 の慣習で付けるので、トラック名が `master`・`out` や `x/inst` の形だと ID が重なって描画のエラーになる (今の作曲は使っていない)。
  - 配線にする前の描画は `crates/core/src/legacy.rs` に残し、新旧の PCM を比べるテストに使った (`ibgm-core` の `matches_legacy` は examples・fixtures、
    `ibgm-compose` の `tests::render::legacy` は全ジャンル × seed 1・2・42 で `--ignored`)。段 1b は PCM を変えるので、段 1b の最初のコミットで消した。
- ぶつかる所: `render.rs`・`fx.rs` を触る作業 (今動いている 2 作業 — hardstyle 系のリード/ベースと発振器の濁り — は主にジャンルと音源のプラグインで、ここは触らない見込み。触るなら直列)。
  音を変える作業が main に入ると baseline の取り直しが要る。

#### 段 1b: 揃えの規則を決定どおりに (D7・D8・N4)

- 中身: サイドチェイン・トリガー・パラメータのポートも揃える (D8)。前打ちを音源の遅れにする (D7。この段では本体が `DrumParams::preroll` を見て遅れを決め、イベントは拍の位置のまま `pre` に前打ちの長さを渡す。プラグインは変えない)。
  遅れのあるノードの `Ctx` と制御ブロックの頭を音楽の時刻に揃える (N4 = a)。
- 触るファイル: `crates/core/src/graph.rs`・`lower.rs`。
- 合格の条件:
  - baseline の違いが、次の曲だけであること: 遅れのあるノード (`oversample: true` の歪み、先読みのリミッタ) を持つ曲、クラップを持つ曲 (曲頭付近だけ)。違ったファイルを一覧にする。
  - **違った曲の音の差を測って報告する** (D8 の決定): ファイルごとに、差 (新 − 旧) の信号のピークと RMS (dBFS)、差が最大の位置 (小節・拍)、どの規則が効いたか (サイドチェイン・duck・前打ち・オートメーション)。
    測る道具は N7。ユーザーが `cargo live` で聴いて確かめる。
  - 遅れを足しても PCM が変わらないことのテスト: 1 トラックに遅れだけを宣言するテスト用のノードを挟んだ曲と挟まない曲の PCM が一致 (N4 = a)。
- 流すテスト: `cargo test --release -p ibgm-core`、baseline の compare (違いの一覧)、差を測る道具。
- ぶつかる所: 段 1a と同じ。違いの一覧は、その間に main に入った音の変化と混ざらないよう、同じ基準で取る。
- 実装の記録 (2026-12-18):
  - 入力の遅れ L は `CTRL` の倍数に切り上げる (足りない分は Lag。renderer の入力だけは切り上げない)。制御ブロックの頭が `MAX_BLOCK` の区切りと重なり、
    SDK の `run_effect` が呼び出しごとに Ctx を持ち越さない (区切りの頭に `Control` が要る) 今の形のままで済む。曲全体の遅れが最大 `CTRL` − 1 増えるだけで、音は変わらない。
  - 音楽の時刻 0 より前 (描画の位置 f < L) も描き、Ctx は時刻 0 のもの (Ctx の `frame` は u64 で負にできない)。
    描かずに無音にする形も試したが、線形位相の FIR (oversample) の前の揺れが後ろのノードに届かなくなり、hardstyle 系の曲頭のキックに差 (ピーク -29 dBFS) が出たのでやめた。
  - 揃えのために遅らせたパラメータの値ストリームは、曲頭の遅れの間は NaN (値なし。受け手は譜面の値のまま)。
  - duck・notepan のトリガーは今どおり作る時に渡す (ポートは段 4)。音楽の時刻 (`ctx.frame`) で比べるので、N4 で揃う。イベントの lag のノードは要る所が無いので作っていない。
  - クラップの前打ち (D7) は、本体が `DrumParams::preroll` から遅れを決め、ノートオンは拍の位置で `pre` に前打ちの長さを渡す (プラグインは変えない)。
  - 合格の条件のテスト: `added_latency_does_not_change_pcm` (サイドチェインの検出元でも掛かる側でもあるトラックに、`CTRL` の倍数でない長さの遅れだけのノードを挟む)。
  - 差の測り方: `cargo xtask wavdiff` (N7 の a) を作り、`scripts/baseline.sh compare` が違った WAV ごとに呼ぶ。
    examples・fixtures (25) と全ジャンルの seed 1 の曲 (30) を、各コミットのバイナリで描いて比べた。違ったのは遅れのある 4 曲だけ:

    | 変更 | 曲 | 差のピーク | 差の RMS | ピークの位置 | 効いた規則 |
    |---|---|---|---|---|---|
    | N4 | eurobeat | -64.6 dBFS | -89.3 dBFS | 112 小節の頭 | oversample のリードの phaser (`sync`) の LFO の位置が 32 サンプル動く |
    | N4 | uplifting | -62.3 dBFS | -87.6 dBFS | 117 小節の頭 | 同上 |
    | D8 | euphoric | -18.0 dBFS | -67.5 dBFS | 121 小節の頭 | サイドチェイン (kick の hardclip の遅れ 64 サンプル) とオートメーションが同じくらいずつ |
    | D8 | rawstyle | -28.4 dBFS | -67.6 dBFS | 89 小節の頭 | サイドチェインが主 (オートメーションだけなら RMS -76 dBFS) |
    | D8 | eurobeat | -30.7 dBFS | -80.6 dBFS | 121 小節の頭 | オートメーションが主 (サイドチェインだけならピーク -50 dBFS) |
    | D8 | uplifting | -29.5 dBFS | -87.2 dBFS | 129 小節の頭 | オートメーションが主 (サイドチェインだけならピーク -53 dBFS) |
    | D7 | (なし) | | | | クラップのある 49 曲で 1 ビットも変わらない (曲頭の前打ちは時刻 0 より前に出て、詰める頭に入る) |

    ピークはどれも区切りの小節の頭 (オートメーションの値が段で変わる所) で、ずれ (32〜64 サンプル) が揃った分の差。

#### 段 2: 譜面の型を配線に、作曲は `Draft` を下ろす

- 中身: `Score` の `tracks`・`master` を `nodes` に替える (6 章)。今の `Track`・`Master`・`Placement` (の `param`) は作曲のまとまり `Draft` (N8) に移す。
  作曲は `Draft` を組んで最後に `Draft::lower()` で `Score` にする (D18。8.1)。`Hooks::finish` の型を `fn(&mut Draft, &Plan)` に。
  下ろしは `bandlimit` → `limiter` → `renderer` と全ノードの `group:` を必ず付ける。YAML の読み書き・配線のエラー (3.5) と警告 (4.12)。
- 触るファイル: `crates/core/src/score.rs` (`Score`・検証)、新しい `crates/core/src/draft.rs` (今の `Track`・`Master` と `lower`)、`lower.rs` (段 1a のものを `Draft` から)、`render.rs` (配線の `Score` から描く)、
  `crates/compose-std/src/compose.rs` (`Builder`・`Hooks`)・`compose/sound.rs` と `sound/` の下、`crates/genres/*/src/*.rs` (`finish` の型と `s.tracks` などの書き換え。機械的)、
  `crates/compose/src/` (公開の面。`Draft` も返す入口を足す)、`crates/compose/src/compose/tests/` (373 か所の `.tracks` は `Draft` を見る形に)、`src/main.rs` の `bench` の譜面 (今は古い形の YAML を文字列で組んでいる)。
- 合格の条件:
  - **譜面のダイジェストが変わらない**: この段のダイジェストは `Draft` の YAML から今と同じ形で取る (段 3 で切り替える)。全ジャンルで「1 行も変わらない」= 作曲が変わっていない。
  - baseline の compare が段 1b の結果と一致 (生成の譜面のファイルは形が変わるので、比べるのは WAV と表示。譜面は `Draft` の YAML で比べる)。
  - 全ジャンル × ダイジェストの曲で、下ろした譜面の renderer の直前が `limiter`、その前が `bandlimit`。全ノードに `group:`。
  - YAML の往復 (読む → 書く → 読む が同じ)。エラーの文言のテスト (3.5 の表を 1 つずつ)。
- 流すテスト: `cargo test --release -p ibgm-core`、`IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --test-threads=3 --skip tests::render` (ダイジェストを含む)、
  `IBGM_GENRES=<数ジャンル> … tests::render`、baseline の compare、`bench` の前後。
- ぶつかる所: **全ジャンルのクレートを触る** ので、作曲の並行の作業 (新ジャンル・音色の仕上げ) と必ずぶつかる。作曲の担当が少ない切れ目に入れ、短く終わらせる (中身は型の書き換えだけ)。
- 実装の記録 (2026-12-18):
  - ユーザーの決定 (この段で): `Draft` のトラック名が下ろした ID と重なる (`master`・`master/…`・`out`、`a` と `a/inst` のようなトラック同士) のは**エラー**。
    どの名前がなぜ使えないかを文言に出し、自動で名前を変えない。同じパラメータを違う書き方 (`fx.eq.hp` と `fx.0.hp`) で 2 本オートメーションするのもエラー。
    配線の譜面 (`nodes`) の ID には予約語は無い (6.8 のまま)。
  - 古い形の譜面 (`tracks:`・`master:` の行がある) は、`Score::from_yaml` が `Draft` として読んで下ろす (仮の橋。段 3 で案内のエラーにする)。
    examples・fixtures・保存済みの譜面・`--after` はこの橋で今までどおり読める。
  - `Draft::lift` (下ろした譜面 → `Draft`。6.8 の慣習の ID のときだけ) を足した。`After::of`・`Endless::note`・`Fingerprint::of`・`kick_beats` は
    `Draft` と `Score` のどちらでも受ける (`Song`)。読んだ譜面・生成した譜面 (`generate` は下ろした `Score` を返す。`Draft` は `generate_draft`) をこれで見る。
    戻した `param` は正規の形 (`fx.<番号>.<名前>`)。
  - env の出力の名前: 音源のパラメータはその名前 (`.` は `_` に。`filter.cutoff` → `filter_cutoff`)、エフェクトは `fx<番号>_<名前>`、ほかは `volume`・`pan`・`input`。
  - D3 は「env の最初の点より前は NaN (値なし。受け手は譜面の値のまま)」で表した (D3 の a を `init:` で書く代わり。1a で a と b の PCM が同じと確かめてある)。
  - duck・notepan の `source` は下ろすときに `in.triggers` (相手の track) にし、作るときに解決する (ポートは段 4)。comp の `source` は `sidechain` の入力 (相手の fx 通過後)。
    配線の譜面に `source:` を書くとエラー。
  - 段 1a から持ち越したもの: セマンティック内番号 (今は全部 0 だけ。範囲の外はエラー)、`ch:` の明示と `ポート.チャンネル` の入力、`group:`、
    renderer に届かないノードの除外 (エラーを調べた後)、mixer の `weights` と `weight[k]` のポート、ポートの数の上限 (D12: 1 ノードの入力 256 チャンネル)、警告。
  - 警告 (renderer の直前が limiter でない) と描いた後の知らせ (0 dBFS を超えたサンプル・0 にした NaN と無限大、超えた時だけ) は、
    `render` コマンドは標準エラー・標準出力に、GUI はエンジンのエラーと同じ下端の赤い行に出す (N1)。
  - ジャンルの crate は `Score` → `Draft` の機械的な書き換えだけ (`finish` と補助の関数の型、hard-techno の試しの描画は下ろしてから)。
  - 作曲の検査は `Draft` を見る (検査の中の `Score`・`generate`・`crate::render` を `crates/compose/src/lib.rs` で `Draft` 向けに差し替え)。
    ダイジェストの検査で、全ジャンル × ダイジェストの曲の下ろした譜面の renderer の前が limiter、その前が bandlimit、全ノードに `group:` を確かめる。

#### 段 3: 変換の道具と、文書・examples の書き換え

- 中身: `infinity-bgm-cli convert` (D17。古い形の YAML → `Draft` → 下ろす)。古い形を読んだ時の案内のエラー。examples・fixtures を変換。ダイジェストをグループ単位に切り替える (9.3)。
- 触るファイル: `src/main.rs` (`convert`・古い形の検出)、`crates/core/src/draft.rs` (古い形の YAML の読み込み)、`examples/*.yaml` (21)、`tests/fixtures/*.yaml` (4)、
  `crates/compose/src/compose/tests/digest.rs` と `digest/*.txt`、`docs/score_format.md` (トラック・エフェクトチェーン・マスターの章を配線に)、`docs/cli.md`、`docs/development.md` (fixtures の説明)、README (書式の説明があれば)。
- 合格の条件:
  - 変換前の譜面の PCM = 変換後の譜面の PCM (全 examples・fixtures、ビット一致)。
  - `render`・`play`・`--after` に古い形を渡すと案内のエラー。再開の状態が古い形の譜面を指していたら、新しい曲から始まる (今の読めない時の動きを確かめて揃える)。
  - ダイジェストの書き直し (`IBGM_BLESS=1`) は、このコミットで 1 回だけ。段 2 で「`Draft` のダイジェストが不変」が通っていることをコミットの説明に書く。
- 流すテスト: `cargo test --release -p ibgm-core`、`-p infinity-bgm` (再開)、`-p ibgm-compose` の `score_digest`、`-p ibgm-player` (fixtures を読むテスト)、baseline の compare。
- ぶつかる所: ダイジェストのファイル (作曲の担当が毎回書き直す) — 段 2 の直後に続けて入れる。examples を書き直す作業 (例の曲の選び直し) とも直列。
- 実装の記録 (2026-12-18):
  - 統括の決定: 古い形を読むコード (`Draft::from_yaml`・`lower`) は消さず `convert` がそのまま使う。`Draft::lift` は公開のまま (`--after`・保存した譜面の読み込み)。
  - `Score::from_yaml` は古い形 (`tracks:`・`master:` の行) を読むと、`convert` を案内するエラー (`OLD_FORMAT`) を返す。render・play・`--after` はファイル名を付けて出す。
    再開の前回の曲が古い形なら、今の「読めない譜面」と同じく新しい曲から始める。直前の曲の履歴 (選び直し用) の古い形のファイルは読み飛ばす。
  - `convert` (`Draft::convert`) は、`tracks:` より前の文 (先頭の項目・clips・コメント) をそのまま残し、`nodes:` を足す。トラック・マスターの行頭のコメントは、
    そのグループの最初のノードの前に移す。行末のコメントは消える (examples・fixtures で 6 つ)。書き換えた文を読み直して下ろした譜面と同じになることを確かめてから書く。
  - 配線の譜面のエフェクトは `source` を書き出さない (duck の既定値 `kick` にしておき、書き出しで省く)。`source:` を書くと読むときにエラー (段 2 の書き出しにあった `source: ""` だけは、保存した譜面を読めるように書いていないのと同じに扱う)。
  - examples (21)・tests/fixtures (4) を `convert` で変換した。変換の前後で PCM は同じ (`scripts/baseline.sh compare`)。
  - テストの中の古い形の短い譜面は、`Draft::from_yaml` で読むか (作曲のまとまりの検査)、配線の形に書き直した。
  - ダイジェストは下ろした譜面から取る: `(head)` (ノードと clips 以外の先頭の項目) と、`group:` ごと (そのグループのノードの YAML と、そのグループの track が使う clips)。
    `master` のグループは mixer・マスターのエフェクトと env の track・gain・bandlimit・limiter・renderer。書き直しは段 3 の最後のコミットで 1 回。

#### 段 4: SDK・ABI をノードの形に (7 章)

- 中身: `NodeKind`・`Node`・ポートの宣言・`create` が遅れを返す。`Source` と `triggers` をやめ、comp・duck・notepan はポートで受ける。`drive`・`hardclip` は遅れを自分で返し、`FxSpec::latency` の特別扱いをやめる。
  `drum` は前打ちを遅れとして返す (段 1b の本体側の特別扱いをやめる)。単純な `Effect`・`Instrument` は残して本体が包む (D24)。SDK の版の minor を上げる。
- 触るファイル: `crates/sdk/src/lib.rs`・`guest.rs`、`crates/core/src/wasm.rs`・`plugins.rs`・`fx.rs`・`graph.rs`、`plugins-src/builtin/{comp,duck,notepan,drive,hardclip,drum}/src/lib.rs` (ほかは版の更新と再ビルドだけ)、
  `plugins-src/example/basic`、`plugins/builtin/*/*.wasm` と `examples/plugins/example/basic/gain.wasm` (`cargo xtask wasm` で作り直し)、`docs/plugins.md` (WASM プラグインの書き方)。
- 合格の条件: baseline の compare が段 3 の結果と一致。プラグインの単体テスト。第三者の見本が読める。古い版の WASM は読み込みのエラー (今の `same_minor` の文言)。DJ のミキサー (`Fx::from_kind`) が今どおり動く。
- 流すテスト: `cargo xtask wasm`、`cargo test --release -p ibgm-core`、`-p fx-comp`・`-p fx-duck`・`-p fx-notepan`・`-p fx-drive`・`-p fx-hardclip`・`-p inst-drum` (パッケージ名は各 Cargo.toml で確かめる)、`-p ibgm-player`、baseline、`bench` の前後。
- ぶつかる所: `plugins-src/builtin/` と `.wasm` を触る作業 (発振器の濁りの作業がシンセ・オシレータを触っているなら、その取り込みの後)。`.wasm` は 2 進のファイルで、ぶつかると作り直すしかないので直列。
- 実装の記録 (2026-12-18。SDK 0.3.0):
  - 区切り 1 (単純な形の受け渡し):
    - `Source` と `create` の `triggers` をやめた。`EffectKind::inputs()` で入力ポートを宣言する。単純な形が持てる入力は、ステレオの値 1 本 (`process` の `sc`) かイベント 1 本 (`Effect::event`) を 1 つまで。
      comp は `sidechain`、duck・notepan は `triggers`。duck・notepan はノートオンを `event` で受けて、次の `process` の頭で数える (ブロックの頭の `ctx.frame` を、今までの「過去のトリガー」と同じに使う)。
    - 遅れは `Effect::latency()`・`Instrument::latency()` (作った後は変わらない)。WASM の `ibgm_create` は遅れも返す (7.3 のとおり)。
      SDK の trait は `create` の返り値を `(Box, u32)` にせず、インスタンスのメソッドにした (DJ のミキサー `Fx::from_kind` など、遅れを使わない呼び手が今の形のまま書ける)。
    - `drive`・`hardclip` は `oversample` のとき 64 を、`drum` はクラップの前打ちの長さを、`synth` はオーバーサンプルのとき縮める FIR の遅れを返す。
      本体の `FxSpec::latency`・`DrumParams::preroll`・シンセの遅れの特別扱いを消した。ノートオンの `pre` も無くした (前打ちは遅れの中で鳴らす)。
    - 本体: lower は `Effect` のノードに入力ポート (`extra`) を足し、イベントのポートは出来事に混ぜ、値のポートは `sc` に渡す。lag がイベントも遅らせる (段 1b の「イベントの遅れの揃えはまだ」のエラーを消した)。
    - comp・duck・notepan の `source` のパラメータはプラグインから消した (本体の `FxSpec` の構造体には `Draft` の配線のために残る)。`Draft` の `source` で配線できるのは組み込みの 3 つだけ。
  - 区切り 2 (ノードの形):
    - SDK に `NodeKind` (`inputs`・`outputs`・`create(p, sr, seed)`)・`Node` (`set`・`control`・`latency`・`run(io, ev)`)・`NodeIo`・`PortDesc`・`Count`・`port_sizes` (D12 の上限の検査) を足した。
      `run` の `ev` は `Set`・`Control` (32 ごと) で、区切って呼ぶのはノードの役目 (見本の `split` の書き方)。入力のイベントは `io.ev_in` にポートごと。
    - 譜面: 登録簿のノードは `{type: 名前, …パラメータ}` で、エフェクト・音源と同じ書き方。入出力の名前は、番号の長さが 1 なら `名前`、ほかは `名前[番号]`。
      配線の参照 `split.copy[1]` の番号の解決を足した (範囲の外は「番号は 0〜n です」)。必須の入力が無いとエラー。出力の検査 (`GUARD_LIMIT`) は第三者のものだけ、ブロックごとに全出力。
    - WASM: マニフェストに `node <名前>`・`in`・`out <名前> <value2|value1|events> <番号の長さ|param:名前> [required]` の行。
      `ibgm_node_io()` が 4 つの置き場 (値の入力・値の出力・入力のイベント・出力のイベント) の位置を返し、`ibgm_node_run(n, nev, nin) -> nout` で 1 ブロック。
      置き場はゲストが `create` の時に宣言から確保する (本体は位置がメモリの中かだけ確かめる)。イベントの 8 語目にポートの番号を入れるので、
      WASM のポートで受け渡すイベントはノートオン・オフだけ (`Control` は 8 語すべてを使う。ネイティブのノードは制限なし)。
    - ノードの数値のパラメータは 63 個まで (1 ブロックの `Set`・`Control` が出来事の欄 512 個に入る数)。入力・出力のイベントは 1 ブロックで 512 個まで (超えた分は捨てる)。
    - 古い版の WASM: 先にマニフェストだけ読んで版を確かめるようにした (今までは関数の型の照合が先に失敗して「failed to convert function」になっていた)。
    - 見本 (`plugins-src/example/basic`) にノード `example/basic/split` (入力 `audio`、出力 `mid` (モノ) と `copy[i]` (番号の長さはパラメータ `copies`)) を足した。
  - 統括の決定を待たずに推奨の案で進めたもの: 遅れをインスタンスのメソッドに・ノードの `run` に `Set`・`Control` を渡す・イベントの上限 512・ノードの数値パラメータ 63 まで・
    ノードの種は音源と同じく譜面の中の位置から。
  - 結果: baseline の compare が段 3 と一致 (全ファイル)。全 30 ジャンルの seed 1 の PCM がビット一致。

#### 段 5: 新しいノード (voices・merge・mux・downmix・loopback)

- 中身: 4.5〜4.9 のノードと、ループの部分の回し方 (5.6)。
- 触るファイル: `crates/core/src/graph.rs` (とノードを分けるなら `crates/core/src/nodes.rs`)、`docs/score_format.md` (ノードの一覧)。
- 合格の条件: ノードごとの単体テスト (voices の割り当て・奪い方・レガート、merge の id の振り直し、mux の切り替え、loopback の遅れがちょうど `delay` サンプル、循環のエラー、下限 256 より小さい `delay` のエラー)。
  ループを含む曲で、チャンクの大きさ・スレッド数を変えてもビット一致。既存の曲は変わらない (baseline の compare が一致)。
- 流すテスト: `cargo test --release -p ibgm-core`、baseline。
- ぶつかる所: 少ない (`graph.rs` だけ)。
- 実装の記録 (2026-12-18):
  - ノードは `crates/core/src/nodes.rs` に分けた。譜面の `type:` は `voices`・`merge`・`mux`・`downmix`・`loopback-send`・`loopback-receive`。
  - ループの部分: 順序づけと遅れの計算では receive → send をループバックの辺として足し、強連結成分 (Tarjan) ごとに回す。
    1 ノードの成分は今までどおり。2 つ以上の成分 (ループの部分) は 5.5 の 5 のとおり、外から入る辺の遅れの最大 E に揃え、中の辺には Lag を入れず、
    中のノードの宣言の遅れは数えない (出力の遅れは全部 E)。ループにならない receive (ただの遅れの線) の出力の遅れは、読む send の入力の遅れ。
    循環の検査はループバックの辺を除いた配線で今までどおり。renderer から届かないノードの除外は、届く receive が読む send を残す。
  - 回し方: ループバックがあれば、配線の全部を `MAX_BLOCK` ごとに回す (5.6 は「ループの部分だけ細かく」だが、ループのある曲はまだ無いので簡単な形にした。
    重さが問題になったらループの部分だけにする)。send は入力を「receive の delay の最大 + `SEG`」の輪に描画の位置で書き、receive は p − delay を読む。
    delay ≥ `MAX_BLOCK` ≥ 区切りの長さなので、読む所は前の区切りまでに書き終わっていて、同じ区切りの中の send と receive の順番は結果に効かない。
  - mux の `select` は制御ブロックの頭で読む (ほかのパラメータのポートと同じ)。切り替えた時に混ぜている途中で、また切り替わったら、その時の選んでいた入力から混ぜ直す。
  - voices の値の出力は出来事の位置で変わる (サンプル単位)。レガートのノートは開いている声のうち、いちばん新しく発音した声に続ける。
    置き換わった・奪われたノートの NoteOff は捨てる (奪ったときに出してある)。merge は (入力の番号, 元の id) を NoteOff で忘れる。
  - 範囲の検査: `voices` は 1〜64、merge・mux の入力は 64 本まで (D12。2026-12-19 に 65536 へ。5.4)、loopback の `delay` は 256 以上 (D10)、`from` が send でなければエラー。
  - 段 4 の未確認だった古い版の WASM のエラーは、見本の `.wasm` の版の文字だけを書き換えたもので自動のテストにした (`wasm_rejects_old_sdk`)。

#### 段 6: 作曲の配線の API (`b.send`・`b.bus`・`b.node`)

- 中身: 8.1 の API。まだ使わない (段 7 で使う)。
- 触るファイル: `crates/compose-std/src/compose.rs`・`crates/core/src/draft.rs`。
- 合格の条件: API の単体テスト (センドの mixer の入力が増える、グループが付く)。ダイジェストは不変。
- 流すテスト: `-p ibgm-compose -- --skip tests::render`。
- ぶつかる所: `compose.rs` を触る作業と直列 (小さい)。
- 実装の記録 (2026-12-18):
  - `Draft` に `buses` (`Bus { name, volume, pan, fx, from, sends }`) を足した。トラックの型は変えていない (経路はバスの側に持つ)。無ければ YAML にも出ない。
    - `from`: 出力 (fader の後) を全部このバスへ送るトラック。そのトラックはマスターへ直に行かない。行き先は 1 つ (2 つのバスの `from` に書くとエラー)。
    - `sends`: fader の後から `amount` 倍を分けて送るトラック (マスターへの出力はそのまま)。自分の `from` のトラックからは送れない。
  - 下ろし: バス `verb` は `verb` (mixer) → `verb/fx0`〜 → `verb/fader` (グループ `verb`)。mixer の入力は `from` の fader の後に、送りの `<トラック>/send<k>`
    (fader の後の gain、グループはトラック)。マスターの mixer の入力は、バスへ行かないトラックの fader の後に、バスの fader をバスの順に。
    バスの無い譜面は今までと同じノード・同じ並び。`lift` は id がグループと同じ mixer (マスター以外) をバスとして戻す (`from` は fader、`sends` は gain から)。
  - 送りを gain のノードにしたのは、`lift` で「全部送る」と「分けて送る」を見分けるため (どちらも mixer の重みで書くと、量 1 の送りと区別できない)。
  - サイドチェイン: エフェクトの `source` にバスの名前を書ける。comp はバスの fx 通過後 (fader の前) を `sidechain` へ。duck・notepan はバスにノートが無いのでエラー。
    バスのエフェクトの `source` にトラックも書ける (オケヒのバスのコンプをキックで、など)。
  - 作曲の API (`Builder`): `b.bus(名前, fx, 音量)`・`b.route(トラック, バス)`・`b.send(トラック, バス, 量)`。`route`・`send` は、バスが無ければチェーン無し・音量 1 で作る。
    `finish` は除いたトラックへの経路を外し、入力の無くなったバスを除く。`Hooks::finish` から `Draft::buses` も触れる。
  - `b.node` (生のノード) は作っていない (`lift` で戻せる形が決まらないため。声ごとの処理・ループバックを作曲で使う時に決める)。
  - バスはマスターへだけ出す (バスからバスへは無い)。バスのパラメータのオートメーション (env の clip) と、送る量のオートメーションは無い。

#### 段 7: 残響の共有 (決定 8)

- 中身: 作曲のリバーブをセンドに (どのパートを共有のリバーブに送るか、ジャンルごとの量は別に決める)。
- 触るファイル: `crates/compose-std/src/compose/sound.rs`・`sound/chains.rs`、使うジャンル。
- 合格の条件: 意図した変化なので PCM・ダイジェストは変わる。既存の大きさ・帯域・ステレオの検査 (`tests/` の `stereo`・`sound` など) が通る。リバーブの数が減ったことをダイジェストと譜面で確かめる。ユーザーが聴く。
- 流すテスト: 変えたジャンルの `IBGM_GENRES=… tests::render`、`-p ibgm-compose` の作曲のテスト、`bench` の前後。
- ぶつかる所: そのジャンルを触る作業。
- 実装の記録 (2026-12-19。ユーザーの決定: 3 系統の共有・リバーブも作り直す (プレート + FDN、初期反射つき、定位を保つ)):
  - **リバーブ** (`plugins-src/builtin/reverb/src/tank.rs`): `reverb` に `algo` (`freeverb` 既定・`plate`・`hall`) と `early` (初期反射の量) を足した。
    既定は今の Freeverb のままで、既存の譜面・examples の音は変わらない (別の種類にせず項目を足したのは、オートメーション・`chains.rs` の型・
    `space_fx` の duck・freeze など reverb を前提にした所をそのまま使えるため)。
    - plate = Dattorro のプレート (入力の拡散 4 段 + 2 つの半分の 8 の字の帰還、揺れるオールパス)、hall = 8 本の FDN (アダマール、線ごとの減衰を
      RT60 から、帰還路に 1 次のローパス (高い所ほど早く減る)、線の長さの揺れ、入力の拡散 4 段)。
    - 定位: 左右の入力を、長さを 3 % ずらした 2 つの残響に別々に通し、反対側へ 0.3 倍だけ混ぜる。初期反射は左右で別の 8 タップ (2〜50 ms、
      一部は反対側から)。左だけの音の残響は左に 6〜8 dB 寄り、真ん中の音の尾は左右の相関がほぼ 0 (広がる)。Freeverb は入力をモノにまとめる。
    - `size` → RT60: plate 0.1 + 2.8·size^1.2 秒、hall 0.1 + 5.6·size^1.2 秒 (size 0 で尾がすぐ消える。ギャップで size を 0 へ下げる既存の
      オートメーションをバスで使うため)。部屋の大きさ (線の長さ) は作った時の size で決まる。
    - 大きさ: 同じ mix で Freeverb と同じくらいの残響の大きさ (続くノイズで、plate 0.35 ↔ Freeverb 0.5、hall 0.6 ↔ Freeverb 0.8 が ±0.2 dB)。
      これで今のトラックの `mix` をそのまま送る量にできる。
    - 検査: `level_matches_freeverb`・`keeps_stereo_image`・`decay_follows_size` (RT60 ±35 %)・`freeze_holds_tail_space`。
  - **delay** に `dry` (元の音の量、既定 1) を足した (バスではエコーだけを返す)。
  - **譜面 (作曲のまとまり)**: バスに `clips` (バスのエフェクトの数値のオートメーション。`<バス>/clips` の track に下ろす) を足し、トラックの
    clips に `param: send.<バス>` (送る量のオートメーション。送りの gain の `gain` へ) を書けるようにした。`lift` で戻せる。`prune_buses` は、
    無い clip を指すバスのオートメーションと、無くなったバスへの送る量のオートメーションも外す。
  - **共有の空間** (`crates/compose-std/src/compose/sound/space.rs`、作曲の最後 = `transition::throws` の後): ジャンルの `SoundDef::share`
    (`ShareDef`。None なら何もしない) があれば、トラックのリバーブ・ディレイを外して 3 つのバスへの送り (fader の後) に替える。
    - バス: `verb_room` (plate、size 0.35 = RT60 0.9 秒、predelay 15 ms、lowcut 300・highcut 8000 Hz、damp 0.5、揺れ 0.5、初期反射 0.6)、
      `verb_hall` (hall、size 0.6 = 3.1 秒、30 ms、250・6500 Hz、damp 0.45、揺れ 0.5、初期反射 0.4)、`echo` (ディレイ。時間・帰還は主旋律
      (無ければ最初にディレイのあるトラック) のもの、ピンポン、帰還路に damp 0.4・lowcut 400 Hz)。どれも wet だけ。
      返りの音量は部屋 0.89 (−1 dB)・ホール 0.7 (−3 dB)・ディレイ 1 (`ShareDef::ret`。rawstyle seed 1 の snare・pad・vox・keys で、前のトラックの
      リバーブと残響だけを比べ、同じ mix で部屋が +1.2 dB、ホールが +3.8〜4.0 dB 大きかった分。ホールは入力を狭めた (下) 分 1 dB 戻した。
      0.63 では euphoric seed 2 の peak がリミッタに届かず (-1.35 dBFS) `euphoric_loudness` が落ちた)。
      2 つのリバーブは入力の Side を 0.3 倍 (`spread`) にし、返りの Side を 1.6 倍 (`width`) にする。送りは fader の後 = トラックの width の後
      なので、width で広げたパッド・vox の Side が大きいまま響き、真ん中の残響が前 (Freeverb は入力をモノにまとめ、width はその後) より
      大きくなって主役を覆った (rawstyle seed 1 のビルドで pad の Mid が +9 dB。`lead_stands_out` が落ちた)。入力を狭めた分、返りを広げて
      曲全体の広がりを前と同じくらいに (`stereo_width_and_mono` の S/M)。spread 0.3 でも左だけの音の残響は左に寄る (5 dB ほど)。回答の目安
      (部屋 0.4〜1.0 秒・10〜20 ms・250〜400 / 6〜10 kHz、ホール 2.0〜4.5 秒・25〜50 ms・200〜350 / 5〜8 kHz、ディレイの帰還 20〜45 %・LP・HP) の中。
    - 行き先: リバーブの size が 0.6 未満なら部屋、以上ならホール (今の `chains.rs` の型 (プレート風は 0.75 倍) と sound_design.md の
      使い分け (ルーム 0.3〜0.5、ホール 0.8〜0.95) の境)。ディレイは `echo`。
    - 送る量: 今のトラックの `mix` × ジャンルの倍率 (`ShareDef::scale`。標準は全部 1 倍)。
    - オートメーション: `mix` (ブレイクで深く・スローなど) は送る量へ。ただしギャップの間に返りを半分にする型 (`gap_wet_*`、ロールの
      鍵盤) は、鳴っている残響ごと下げたいので、バスのリバーブの `mix` へも写す (送る量を下げても、もう鳴っている尾は残り「間」が埋まった。
      uplifting seed 2)。`size` (ギャップの尾を切る) はバスへ RT60 の比が同じになるように (Freeverb の size → RT60 から)、`feedback` は値の比で
      写す (同じ位置は最初の 1 つ。どのトラックも同じ形)。ディレイの `time` (3 連の区間) は時間の元にしたトラックのものだけ移す。
      ほかの項目のオートメーションは外す。
    - 替えないもの: バスへ全部送っているトラック (オケヒの層)、変わり目の FX のトラック (ライザー・チャイム・インパクト・ダウンリフトなど
      `transition::is_fx_track`。1 拍のエコーやチャイムの 1 小節の残響はユーザーの感想で決めた音作りの一部)、元の音を減らすリバーブ (dry < 1)、
      同じ種類を 2 つ以上挿したトラック、バスに挿したエフェクト (eurobeat のオケヒの残響 `orch_verb`・ディレイ)。
  - **適用したジャンル**: eurobeat・uplifting・euphoric・rawstyle (`share: Some(&ShareDef::STD)`)。残り 26 ジャンルはまだ (次の作業で系統ごとに)。
  - 送りの表 (4 ジャンル × seed 1・2・3・42・20261210 の譜面から。量は曲による幅):

    | ジャンル | 部屋 (`verb_room`) | ホール (`verb_hall`) | ディレイ (`echo`) |
    |---|---|---|---|
    | eurobeat | snare 0.13〜0.17、vox 0.12 (4 曲) | pad 0.22〜0.32、lead 0.10〜0.12、riff 0.07〜0.08、vox 0.13 (1 曲) | lead・riff・lead2・主旋律の層 (lead_wide・lead_air・lead_sub ほか)・vox・vox_dbl・arp 0.16〜0.24、perc 0.12〜0.16 |
    | uplifting | snare 0.13〜0.17、clap 0.18〜0.21、vox 0.12〜0.14 (3 曲) | pad 0.22〜0.29、keys 0.21〜0.33、lead 0.11〜0.14、vox 0.13〜0.14 (2 曲) | lead・lead2・主旋律の層・keys・arp・pizz・vox 0.17〜0.25、perc 0.12〜0.16 |
    | euphoric | snare 0.13〜0.17、clap 0.18〜0.21 | pad 0.22〜0.34、keys 0.28〜0.40、vox 0.22〜0.29、lead 0.16〜0.20 | lead・主旋律の層・keys・arp 0.14〜0.24、screech 0.28〜0.50、perc 0.12〜0.16 |
    | rawstyle | snare 0.13〜0.17、clap 0.18〜0.21、keys 0.45 (1 曲) | pad 0.26〜0.39、keys 0.32〜0.46、vox 0.26〜0.34、lead 0.29〜0.33 | lead・keys・arp・chords 0.12〜0.28、screech 0.28〜0.50、perc 0.12〜0.16 |

  - 前後の計測: docs/sound_baseline.md 11 章。
  - 送りの表の量は送りの gain (返りの音量を掛ける前)。
  - 計測・検査の側: トラックごとの寄与を測る検査 (`tests::sound::stems`)・単体で鳴らす検査 (主旋律の層・uplifting の音) は、
    `inline_space` / `with_space` で共有のバスを送っていたトラックのインサート (mix = 送る量 × 返りの音量、元の音は残す) に戻して測る
    (リバーブ・ディレイは入力に対して線形なので、足すとバスの出力と同じ。ギャップの尾のバスのオートメーションは外れる)。
    `sound_baseline` の残響の比は送り先のバスも鳴らし、リバーブ・ディレイの本数はバスも数える。

### 9.3 ダイジェストの扱い

- 今のダイジェスト (`crates/compose/src/compose/tests/digest.rs`) は、譜面を `(head)`・`(master)`・トラック名ごとに分けてハッシュを取っている。
- 段 2 では `Draft` の YAML から今と同じ形で取る (変わらないことが「作曲が変わっていない」証拠)。
- 段 3 で、下ろした譜面の `group:` ごとに、そのグループのノードと使う clips を混ぜる形に切り替える (`master` のグループは `master`・マスターのエフェクト・`bandlimit`・`limiter`・`renderer`)。書き直しは 1 回。
- 以後、作曲の変更がどのジャンルのどのグループを変えたかが分かる (今のトラック名の単位と同じ粒度)。

### 9.4 PCM の一致のまとめ

| 段 | PCM | 確かめ方 |
|---|---|---|
| 1a | 一致 | baseline |
| 1b | 変わる (遅れの揃え・前打ち・N4) | 違ったファイルの一覧と、差の大きさの報告 |
| 2・3・4・5・6 | 一致 | baseline、段 2 はダイジェストの不変も |
| 7 | 変わる (残響の共有) | 既存の検査と、ユーザーが聴く |

一致のはずの段で違いが出たら、不具合として扱う。

## 10. 決まった点

### 10.1 決まった点 (2026-12-17、ユーザーの決定)

| # | 項目 | 決定 | 選ばなかった案 (記録) |
|---|---|---|---|
| D1 | パラメータの変化の渡し方 | a: 配線の上は 1 サンプルごとの値ストリーム。プラグインには制御ブロックの頭の値を `set` で渡す。サンプルごとに欲しいノードは入力ポートとして宣言する | b: 全部を列で渡す、c: イベント (`Set`) のまま |
| D7 | クラップの前打ち | a: 音源の遅れの宣言 (4.2)。段 1b で本体側、段 4 でプラグインが返す | b: 今の特別扱い |
| D8 | サイドチェイン・トリガーの遅れ | a: 揃える。変わる曲は段 1b で差を測って報告する | b: 揃えない |
| D9 | ループの中の遅れ | a: ループの部分を 1 つの箱とみなし、外からの入口だけ揃える (5.5 の 5) | b: 遅れのあるノードを禁止、c: `delay` から引く |
| D10 | ループバックの遅れの下限 | a: 256 サンプル (`MAX_BLOCK`) | b: 32、c: 1 |
| D13 | ノード ID とグループ | b: ID は自由な名前 (`a-z0-9_-/`、`/` に意味なし)。ノードごとに `group:`。ダイジェストと計測の単位は group。役割の項目は置かない (6.8) | a: `グループ/役割` を ID に埋める、c: グループなし |
| D14 | マスター・リミッタ | c: 帯域制限とリミッタも普通のノード。renderer はそのまま出す。作曲と変換は必ず置く。置き忘れは警告と描画後の知らせ (4.12) | a: renderer に内蔵、b: `master:` を残す |
| D18 | 作曲の書き換え方 | a: まとまり (`Draft`) で組んで最後に配線へ。書けない所だけノードを直接 (8.1) | b: 全部ノード直書き |

### 10.2 推奨で進める点 (異論があれば変える)

ユーザーの指示で、次は推奨の案 (a) で進める。本文はこの形で書いてある。異論があれば変える。

| # | 項目 | 進める形 | ほかの案 |
|---|---|---|---|
| D2 | オートメーションの値の中身 | 段 6 までは今の 32 サンプルの階段 (一致のため)。補間にするかは後で別に決める | 最初から補間 |
| D3 | env の最初の点より前 | 出力に `init:` (変換と下ろしが、つなぐ先のパラメータの譜面の値を入れる)。段 1a で同じ値の `set` が音を変えないことを確かめ、変えるなら「未定の間は送らない」に切り替える | NaN で未定、最初の値を延ばす |
| D4 | テンポ・拍の位置 | 配線しない。エンジンが `Ctx` を配る | 値ストリームで配線 |
| D5 | イベントのチャンネル | 持たない | `value` とみなす |
| D6 | ノートごとの表現 | 今の項目 (`id`・`midi`・`vel`・`legato`・`len`) に固定 | 任意の値 (MPE 風) |
| D11 | ループバックで運べるもの | 値ストリームだけ | イベントも |
| D12 | 番号の長さ・ポートの上限 | **2026-12-19 に撤廃** (docs/osc_plugin.md O8・3 章の案 A)。1 ノードのチャンネルの合計の上限は無し。配線の確定で出力のバッファの合計が予算を超えるならチャンクを短くする (5.4)。番号の長さは 1〜65536 (桁違いの値を確保の前に止めるだけ。下の注)。元は「番号 64 まで、1 ノードのチャンネルの合計 256 まで」 | 16 と 64、上限なし |
| D15 | renderer の数 | 1 つだけ。ステムはグループごとの計測の口で | 複数 |
| D16 | オートメーションのクリップ | track の env の配置に `out:`、受け手は `auto:` | 専用のノード |
| D17 | 古い譜面 | 本体の `convert`。古い形は案内のエラー | 自動変換、xtask |
| D19 | つないでいない入力・届かないノード | 音声は無音、パラメータは譜面の値。届かないノードは計算せず警告もしない | 警告、エラー |
| D20 | センドで mixer の入力が増える | 並びに足すだけ | 全部を足す特別な入力 |
| D21 | 声の割り当て | 閉じてからいちばん経った声 → 無ければいちばん古い発音を奪う、レガートは同じ声 (4.7) | 新しいノートを捨てる、ラウンドロビン |
| D22 | 声の音の高さ | MIDI 番号 (f32) | Hz、位相の増分 |
| D23 | 余韻 | 今どおり `bars` で切る | renderer に `tail:` |
| D24 | 単純な `Effect`・`Instrument` | SDK に残し、本体がノードに包む | 全部 `NodeKind` |
| D25 | 遅れの宣言の時期 | 作る時に固定 | 曲の途中で変わる |
| D26 | synth にオシレータのノードを差し込むか | 今は決めない (オシレータのプラグインはノードの形で作る、とだけ決める。7.4) | synth を 2 つに分ける、分けない |

### 10.3 決定を反映して新しく出てきた点 (2026-12-18 に決定)

先頭が推奨。**★** は段 1a・1b に入る前に決めたいものだった。2026-12-18 に全部決まった: N1・N4 はユーザーが a を選び、ほかは推奨の a で進める (0 章の 3 つ目の表)。

#### N1 ★ renderer に NaN・無限大が来た時 (D14 との関係) — 決定: a

renderer は「受け取った値をそのまま」(D14) だが、今は組み込みのリミッタが最後に必ず掛かり、出力は `ceiling` を超えない (NaN が来た時のリミッタの動きは**未確認**)。

- **a (推奨)**: そのままの例外として、NaN・無限大だけは 0 にし、数を数えて描画の後に知らせる (4.12 の 3)。DJ のミキサーのフィルタやリミッタの状態が NaN で壊れるのを防ぐ。有限の値はそのまま。
- b: NaN もそのまま出す (描画の後に知らせるだけ)。
- c: renderer で ±1 に切る (割れはするが、範囲の外は出さない)。D14 の「そのまま」から外れる。

#### N2 `group:` を省いた時 — a で進める

- **a (推奨)**: ノードの ID がそのままグループ (グループ 1 つにノード 1 つ)。手で書く短い譜面で書かずに済む。
- b: 共通の「グループなし」に入れる。
- c: 必須にする (省くとエラー)。

#### N3 音源の乱数の種 — a で進める

今はトラックの位置 `ti` から作る (`score.seed` と `(ti + 1) × 0x9E3779B9`)。

- **a (推奨)**: 音源のノードの「音源の中で何番目か」から同じ式で作る。下ろしと変換はトラックの順に音源を並べるので、今と同じ種になる (段 1a・3 の一致の条件)。ノードを並べ替えると音が変わる (今もトラックを並べ替えると変わる)。
- b: ID の文字列から作る (並べ替えに強い)。今の PCM とは一致しなくなる (段 1b の変化に入れることになる)。

#### N4 ★ 遅れのあるノードに渡す拍の位置と制御ブロックの位置 — 決定: a

今は全部のトラック・マスターに「描画の位置」(詰める前) の `Ctx` を渡し、制御ブロックもその位置で 32 の倍数。遅れのある曲 (`oversample` の歪み・先読みのリミッタ) では、マスターのオートメーションとテンポ同期の LFO が、音に対してその遅れぶん早い。
D7 (前打ちを遅れにする) を入れると、クラップのある曲は全部が「遅れのある曲」になるので、この扱いが PCM に効く。

- **a (推奨)**: ノードごとに音楽の時刻に揃える。入力の遅れが L のノードには、描画の位置 f で `frame = f − L` の `Ctx` を渡し、制御ブロックの頭も音楽の時刻で 32 の倍数の所にする。
  遅れを足しても (前打ちのクラップを入れても) ほかのノードの出す音は変わらない。段 1b で、遅れのある曲のマスターのオートメーションと LFO の位置が直る (PCM が変わる。差を測って報告する)。
- b: 今どおり描画の位置。前打ちの長さだけ、クラップのある全部の曲でマスターの LFO・オートメーションの位置が動く (段 1b の違いがほぼ全曲に広がる)。

#### N5 リミッタの置き忘れの警告の条件 — a で進める

- **a (推奨)**: renderer の直前のノードが `limiter` でなければ警告 (4.12 の 2)。
- b: renderer からさかのぼった道のどこかに `limiter` があれば警告しない (リミッタの後ろに gain などを置いた譜面も通す)。
- c: 警告はせず、描画の後のピークの知らせだけ。

#### N6 bandlimit と limiter を分けるか — a で進める

- **a (推奨)**: 別々のノード (今の部品のまま。帯域制限だけを別の所で使える)。
- b: `limiter` が帯域制限を内蔵する (パラメータで切れる)。置き忘れが 1 つ減る。

#### N7 ★ 段 1b の差の測り方の道具 — a で進める

- **a (推奨)**: `cargo xtask wavdiff A.wav B.wav` (xtask は std だけで書く決まりなので、24bit の WAV を std で読む)。差の信号のピーク・RMS (dBFS) と最大の位置 (秒。小節は表示の側で換算) を出す。`scripts/baseline.sh compare` が違ったファイルごとに呼ぶ。
- b: テスト (`#[ignore]` のレポート) で、同じ譜面を新旧の描画で描いて比べる。旧の描画をコードに残す必要がある。

#### N8 作曲のまとまり `Draft` の置き場 — a で進める

- **a (推奨)**: `crates/core/src/draft.rs` (譜面の隣)。変換 (`infinity-bgm-cli convert`) と作曲の下ろしが同じコードを使える。
- b: `crates/compose-std` に置き、変換は main から compose-std を呼ぶ。core に古い形が残らないが、作曲のクレートの分け方 (docs/compose_split_plan.md) の「共通は小さく」に反する。
