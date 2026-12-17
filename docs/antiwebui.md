# AntiWebUI (anti-webui 0.1.0) 技術検証メモ

検証日: 2026-12-10 / macOS (Apple M4、120Hz 表示) / rustc 1.102.0-nightly (2026-11-18)
対象: https://github.com/bea4dev/AntiWebUI @ `92f70e2` (2026-12-08 時点の HEAD)

追記 (2026-12-17): 本体の固定は `a4a7121` (2026-12-12 の HEAD) に上げた。間の 7 コミットは不具合の直し (トレイ・通知の落ち、閉じかけの窓に届くイベント、
メニューを開き直すときのポップアップの取り違え、はみ出す文字のカリング、GL のヘッドレスの共有デバイス) と、`MenuOptions::kind` の追加 (既定は従来どおり `PopupKind::Menu`) だけで、
こちらの直しは不要だった。wgpu フォークの rev (`ff143ae…`) は本体の Cargo.lock でも変わっていない。この文書の以下の調べは `92f70e2` のときのもの。

凡例: **[確認]** = 実際にビルド・実行・ソースで確かめた / **[推測]** = ソースや docs からの推定 / **[未確認]** = 出来なかった・やっていない

## パス

| もの | パス |
|---|---|
| 検証サンプル (cargo プロジェクト) | `docs/antiwebui-spike/` (Cargo.toml.example, player_spike.rs, cheatsheet.rs) |
| サンプル本体 | `docs/antiwebui-spike/player_spike.rs` |
| 描画結果 (ANTIWEBUI_DUMP_FRAME) | (リポジトリには未収録) |
| clone した本体 | https://github.com/bea4dev/AntiWebUI (rev 92f70e2) |
| 設計文書 (日本語、読む価値あり) | 上記 `AntiWebUI/docs/design/*.md` (特に 02, 10, 21, 38, 39, 41) |

サンプルの起動: `cd player-spike && cargo run --release`。環境変数:
`SPIKE_HZ=0|30|60` (エンジンの送信頻度、0 でアイドル) / `SPIKE_PLAIN_PROGRESS=1` (トランジション無しの自作進行バー) /
`SPIKE_FREEZE=text,level,spec,wave` (指定した表示を更新しない。負荷の切り分け用) / `SPIKE_QUIT_AFTER=秒` (自分で窓を閉じて終了)。
本体側: `ANTIWEBUI_DEBUG_DAMAGE=1` (描いた矩形をログ) / `ANTIWEBUI_FRAME_STATS=-` (終了時にフレーム時間の集計) / `ANTIWEBUI_DUMP_FRAME=x.png` / `ANTIWEBUI_PERF_OVERLAY=1`。

## 結論 (先に)

- macOS ではそのまま使える。ビルドは約 40 秒 (release、クリーン)、起動・描画・別スレッドからの 30Hz 更新まで動いた **[確認]**。
- 欲しいウィジェットは (ファイルダイアログ以外) 全部ある。ファイルダイアログは `rfd` と一緒にビルドできた (実際に開くのは未確認)。
- 別スレッド -> UI は `ui_channel` / `shared_signal` という公式の手段がある。ポーリングは不要 **[確認]**。
- 再描画は変更があった時だけ。アイドルの CPU は約 0.8% **[確認]**。ただし 30fps で描き直すと UI スレッドの CPU が 1 フレーム約 3ms かかり、プロセス全体で 1 コアの 12〜20% になる **[確認]**。配信と同時に使うなら、表示の更新頻度を下げる (15〜20Hz) か、可視化をまとめて 1 つの `gpu_canvas` にするなどの調整が要りそう。
- Windows は `cargo check` (クロス) が通るところまで。**wgpu フォークの `[patch.crates-io]` が必須** **[確認]**。実機では動かしていない。
- 公開から約 5 週間 (2026-11-02 作成) の 0.1.0 で、crates.io 未公開。API は今後も変わる前提で考えたほうがよい。

## 1. 依存方法・ビルド

- crates.io: **未公開** (`crates.io/api/v1/crates/anti-webui` は "does not exist") **[確認]**。git で依存する。
- git 依存 + `default-features = false, features = ["macos", "windows"]` でビルドできる **[確認]**。`wayland` / `x11` / `svg` / `svg-text` は外してよい (`svg()` / `svg::path` の図形ノードは core にあり、`svg` feature は SVG ファイルの読み込み用)。
- `[patch.crates-io]` (bea4dev/wgpu フォーク):
  - **macOS: 無くてもビルド・起動できる** (crates.io の wgpu 30.0.2 で動いた) **[確認]**。
  - **Windows: 必須**。無いと `anti-webui-wgpu` が `wgpu::Dx12AdapterFilter` / `Dx12BackendOptions::adapter_filter` (フォークにしか無い、`#[cfg(windows)]` の所) で 6 エラー (`cargo check --target x86_64-pc-windows-msvc` で確認) **[確認]**。patch を入れると check は通る **[確認]**。
  - 両 OS を同じ Cargo.lock で揃えるため、最初から patch を書くのを勧める。
- 本体の Cargo.lock は利用側に効かないので、フォークは `rev` で固定する (本体の lock の commit は `ff143aeeb126dce521b87f47547565c4b6a6da1e`)。
- ビルド時間 (M4、10 コア、クリーン、release): 本体の例 2 本 46 秒、利用側 (git 依存、最小 feature) 37 秒、rfd 追加後の差分 24 秒 **[確認]**。ロックされたクレートは約 210 個、release バイナリは 16 MB (rfd 無し) **[確認]**。
- 開発時のリンク短縮用に Bevy 方式の `dynamic_linking` feature がある **[未確認]** (試していない)。

### Cargo.toml (実際にビルドが通ったもの)

```toml
[package]
name = "player-spike"
version = "0.1.0"
edition = "2024"

[dependencies]
anti-webui = { git = "https://github.com/bea4dev/AntiWebUI", rev = "92f70e2", default-features = false, features = ["macos", "windows"] }
rfd = "0.17.2"   # ファイルダイアログ (AntiWebUI には無い)

# Windows (DX12) では必須。macOS では無くても動く。rev は本体の Cargo.lock に合わせる
[patch.crates-io]
naga = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
naga-types = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
wgpu = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
wgpu-core = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
wgpu-core-deps-apple = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
wgpu-core-deps-emscripten = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
wgpu-core-deps-windows-linux-android = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
wgpu-hal = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
wgpu-naga-bridge = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
wgpu-types = { git = "https://github.com/bea4dev/wgpu", rev = "ff143aeeb126dce521b87f47547565c4b6a6da1e" }
```

(rfd の行は `cargo add rfd` で入れたもの。実際の Cargo.toml の書き方はそれに従う)

## 2. ウィジェット

`use anti_webui::prelude::*;` ですべて入る。標準部品 (`anti-webui-widgets`、GitHub Primer 風の見た目) は docs/design/21-widgets.md に一覧がある。

| 欲しいもの | AntiWebUI | 状態 |
|---|---|---|
| ボタン | `button`, `primary_button`, `quiet_button`, `danger_button`, `toggle_button(Signal<bool>, label)` | **[確認]** 描画 |
| スライダー | `slider(Signal<f32>, min, max)`, `stepped_slider` | **[確認]** 描画 |
| トグル | `switch(Signal<bool>)`, `checkbox(Signal<bool>, label)`, `tri_checkbox` | **[確認]** 描画 (switch) |
| ドロップダウン | `select(Signal<T>, Vec<(T, String)>)` (ポップアップは別の OS 窓) | **[確認]** 描画 (閉じた状態のみ) |
| リスト | `list_box`, `multi_list_box`, `virtual_list`, `table`, `tree_view` | **[推測]** ソースのみ |
| 択一 | `radio_group(Signal<T>, Vec<(T, String)>)`, `tabs` | **[確認]** 描画 |
| 進行バー | `progress_bar(Fn() -> f32)` (0..1), `indeterminate_progress_bar`, `spinner` | **[確認]** 描画。下の「ハマりどころ」参照 |
| テキスト入力 | `text_field(Signal<String>)`, `number_field`, `search_field`, `text_area_field` | **[推測]** ソースのみ |
| ダイアログ | `dialog(open, on_dismiss, content)`, `alert_dialog` (窓の中のモーダル) | **[推測]** ソースのみ |
| メニュー等 | `menu`, `dropdown_button`, `context_menu`, `tooltip`, `toast` | **[推測]** ソースのみ |
| **ファイルダイアログ** | **無い** (OS ネイティブのダイアログは持っていない。ファイルのドロップ `on_drop_files` はある) | `rfd::FileDialog` を UI スレッドから呼ぶ形でビルドは通った。**実際に開くかは未確認** (クリックできないため) |

- 部品は `Div` を返すので `.w(200.0)` などを続けて書ける。状態は `Binding<T>` で、`Signal<T>` をそのまま渡せる。
- 自作: `div()` + `on_pointer_down/up/move`、`on_click`、`on_hover`、`on_scroll`、`on_key_down` がある。**ドラッグは `on_grab(|g: &GrabEvent| ...)`** が公式で、ボタンを押したまま窓の外に出ても追い続ける (`g.phase` = Start/Move/End/Cancel、`g.local` / `g.delta` / `g.total`)。標準の `slider` もこれで作られている **[確認: ソース]**。`grab_threshold(0.0)` で押した瞬間から開始。
- 実際のマウス・キーボード操作は試していない **[未確認]** (サンプルのボタン・スライダーが押せるかは画面で触って確認する必要がある。本体のテストも合成イベント)。

## 3. カスタム描画 (波形・スペクトラム・メーター)

3 つの方法を見た。

1. **div を並べて `dyn_style` で高さを変える** (メーター、スペクトラムのバー) **[確認]**。32 本でも問題なし。
2. **`svg()` + `svg::path(クロージャ)`** (波形) **[確認]**。クロージャが `kurbo::BezPath` を返し、読んだ signal が変わるたびに作り直される。256 点の折れ線で動いた。
3. **`gpu_canvas::<T: GpuPaint>(props)`** (wgpu で直接描く。WebGPU の `<canvas>` に当たる) **[確認: 本体の例 `gpu_canvas` が macOS で起動]**。props が前回と等しければ描き直さない。大量の点やスペクトログラム (テクスチャ更新) はこれが本命 **[推測]**。wgpu の型は必ず `anti_webui::gpu::wgpu` を使う (crates.io の wgpu とは型が別)。自分のサンプルでは使っていない。
- 画像: `img` / `image_view` もある (docs/22)。毎フレームのピクセル更新は gpu_canvas で `queue.write_texture` が素直 **[推測]**。

負荷の切り分け (下の 5.) では、30fps の CPU はほとんどフレームごとの固定費 (UI 1.0ms + 記録 1.0ms + submit 0.7ms) で、波形やスペクトラムを止めても変わらなかった。なので描き方より「何回描くか」が効く **[確認]**。

## 4. 別スレッドからの状態更新

- `Signal<T>` は**スレッドローカル** (`Copy` なハンドル、`Send` ではない)。ほかのスレッドからは触れない **[確認: ソース]**。
- 公式の手段は 2 つ **[確認: サンプルで両方動いた]**:
  - **`ui_channel::<T: Send>(|msg| ...) -> UiSender<T>`**: `UiSender` は `Clone + Send`。`send` するとキューに積んで UI スレッドを起こす (macOS は dispatch でメインキューに空の `NSEvent` を post)。クロージャは UI スレッドで `batch` の中で呼ばれるので、そこで signal を `set` する。**作ったオーナーが消えると止まる** (ルートの中で作る)。
  - **`shared_signal(v) -> SharedSignal<T>`**: `Mutex` の中の値で `Send + Sync + Clone`。どのスレッドからでも `set` / `update` でき、それを読んでいる UI スレッドの effect が走り直す。少数の値にはこれが一番楽。
- タイマー: `set_timeout(Duration, FnOnce)` (オーナーと一緒に取り消される)。`set_interval` は無いので、コールバックの中で張り直す。
- アニメーションフレーム: `request_frame(|now: Instant| ...)` (次のフレームの前に 1 回。続けるなら中で再度呼ぶ = ディスプレイの周期で回る)。
- UI -> エンジンは普通に `std::sync::mpsc::Sender` をクロージャに捕まえて送ればよい **[確認]**。
- サンプルでは 30Hz で送って UI 側の受信は 27〜28 回/秒 (エンジン側の `sleep(33ms)` + 処理時間のため) **[確認]**。

## 5. アイドル時と負荷

- 再描画は**変更があったときだけ**。描くものが無ければ `CADisplayLink` を止め、CPU を使わない。部分描画 (`IOSurface` の buffer age で変わった矩形だけ) もしている **[確認: ログで "frame unchanged" / "damage N rect(s) x%"]**。
- **fps の上限を決める設定は無い**。描く頻度 = signal を変える頻度なので、上限はエンジン側の送信頻度 (か UI 側の間引き) で決める。`request_frame` で毎フレーム回すと表示の周期 (この機械では 120Hz) で回るので、使わないこと。
- 窓が隠れている間 (`occlusionState`) は描かない、と docs/38 にある **[未確認]**。

計測 (Apple M4、960x640 の窓、scale 1.0、release、10 秒の CPU 時間から計算。ばらつきは ±3% くらい) **[確認]**:

| 状態 | CPU (1 コアに対する %) |
|---|---|
| アイドル (2Hz で 1 行のラベルだけ更新) | 0.8% |
| 30Hz でメッセージは届くが何も変えない (signal を set しない) | 1.7% |
| 30Hz でメーターだけ更新 | 12.4% |
| 30Hz でメーター+スペクトラム+波形 (テキストは止める) | 12.5% |
| 30Hz ですべて更新 (テキスト、進行バー、可視化) | 17〜21% |
| 同上、wgpu の Surface (`ANTIWEBUI_PRESENT=surface`) | 12.5% (1 回だけ。差は誤差の範囲かもしれない) |

`ANTIWEBUI_FRAME_STATS=-` の集計 (30Hz ですべて更新、235 フレーム): 1 フレームの CPU は p50 で 2.96ms (ui 0.96 / record 1.03 / submit 0.68)。GPU 時間は取れなかった ("without a GPU time")。
- GPU 負荷・消費電力は測っていない **[未確認]** (`powermetrics` は sudo が要るので使わなかった)。
- 配信と同時に使うなら: 表示の更新を 15〜20Hz にする、テキストは値が変わったときだけ `set` する (signal は同じ値でも通知する。`memo` は `PartialEq` で止める)、進行バーは自作する、で下げられそう **[推測]**。

## 6. Windows

- バックエンド `anti-webui-windows` (Win32 + DirectComposition の上の DX12、IMM32 の IME、ポップアップ、複数窓、垂直同期のスレッド、`Present1` の dirty rects) は実装済みと docs/39 にある。作者が 2026-11-08 に Windows 11 で `cargo test -p anti-webui-app --test windows` (23 項目) を通している (docs の記述) **[推測: 本人の報告を読んだだけ]**。
- 未実装: OLE の DnD (ファイルのドロップ含む)、TSF。手で触る確認 (ライブリサイズ、DPI が違うモニター間の移動など) もまだ、と docs にある。
- DX12 には wgpu フォークが必要 (上の 1.)。フォークで足しているのは、寝ている dGPU を起こさないアダプタの絞り込みと、DX12 の `PipelineCache` (シェーダーのキャッシュ) **[確認: ソース・docs]**。
- 自分でやったのは `cargo check --target x86_64-pc-windows-msvc` が patch ありで通ることまで。リンク・実行はしていない **[未確認]**。

## 7. 既知のバグ・未実装・不安定さ

- **新しすぎる**: リポジトリ作成 2026-11-02、0.1.0、crates.io 未公開、GitHub の issue は 0 件 (`gh issue list`)。破壊的変更が入る前提で rev を固定する。
- **作者の環境が中心**: 主な開発・計測は Linux/Wayland (ShojiWM、AMD/NVIDIA)。macOS は M1 Pro で自動テスト (合成イベント) 30 件ほど。手で触る確認 (日本語 IME、トラックパッド、ライブリサイズ、⌘Q 等) は未、と docs/38 にある。
- **wgpu のバージョンは AntiWebUI の破壊的変更**: `gpu_canvas` を使うと、wgpu の型を AntiWebUI に合わせる必要がある (`anti_webui::gpu::wgpu`)。
- **フレームのレートを決める設定が無い** (上の 5.)。
- docs/21 の「やらないこと」: 文字を打って項目に飛ぶ操作 (`select`、`list_box`)、メニューバー、`table` の複数選択とセル編集、行の高さが一定でない `virtual_list`。
- アクセシビリティ (AccessKit)、CSS サブセット、要素インスペクタ、C ABI はロードマップ (M2/M3) で未。
- nightly 1.102 で `float_literal_f32_fallback` の警告が大量に出る (下のハマりどころ)。

## ハマりどころ

1. **`[patch.crates-io]` を後から足すと黙って無視される**: Cargo.lock が既に crates.io の wgpu 30.0.2 を持っていると、フォーク (30.0.1) より新しいので "patch ... was not used in the crate graph" の警告だけで無視される。`cargo update -p wgpu` (かロックの削除) で切り替わる **[確認]**。最初から書いておけばこの問題は起きない。
2. **`progress_bar` は幅に 200ms の `transition` が付いている**ので、30Hz で値を変えると毎回アニメーションが走る。描くフレームが約 2 倍 (29 -> 58 回/秒) になり、さらに見た目が変わらないフレームが約 100 回/秒回る **[確認]**。リアルタイムの再生位置には、トランジションの無い自作の div バーを使う (サンプルの `SPIKE_PLAIN_PROGRESS`)。
3. **`.gap(10.0)` などの float リテラルで `float_literal_f32_fallback` の警告** (nightly、将来エラーになる予定の future-incompat)。引数が `f32` に決まらないため。本体の例も同じ警告を 200 以上出す。`10.0_f32` と書くか、当面は `#![allow(float_literal_f32_fallback)]`。将来の nightly で本体側がビルドできなくなる可能性がある **[推測]**。
4. **flex の行の中の `select` が縦に伸びる** (`align-items` の既定が stretch)。親に `.items_start()` を付ける **[確認]**。
5. **`svg().view_box(...)` は既定で縦横比を保つ** (`preserveAspectRatio` meet と同じ) ので、箱と違う比の view_box だと中央に小さく出る。view_box を箱と同じ大きさにして座標を自分で変換するのが簡単 **[確認]**。
6. **`ui_channel` は root (オーナー) の中で作る**。オーナーが消えると届かない。エンジン側へは `UiSender` を move する。
7. **`ui_channel` で受けた後のチャネルが閉じたときの扱い**: サンプルで UI -> エンジンの `mpsc::Sender::send().unwrap()` がエンジン終了後に panic した (自分のバグ)。エンジンが止まっても UI を落とさないよう、送信エラーは無視するかログにする。
8. **`App::run` はメインスレッドで呼ぶ** (macOS では AppKit の都合。違うとエラー)。rfd の同期ダイアログも同じスレッドで呼ぶことになる **[推測: ブロック中は UI が止まる]**。
9. `ANTIWEBUI_FRAME_STATS` は窓を閉じたときに出る。kill では出ないので、`close_window()` を `set_timeout` で呼んで正常終了させた。

## API チートシート (すべてサンプルでコンパイル・実行済み)

```rust
use anti_webui::prelude::*;
use anti_webui::prelude::svg::kurbo::BezPath;

fn main() {
    App::new().title("player-spike").size(960, 640).run(root).unwrap();
}

fn root() -> impl IntoView {
    // signal (UI スレッド専用)
    let now_playing = signal(String::new());
    let level = signal([0.0f32; 2]);
    let wave = signal(vec![0.0f32; 256]);

    // 別スレッド -> UI スレッド
    let tx: UiSender<Frame> = ui_channel(move |f: Frame| {
        now_playing.set(f.now_playing);   // batch の中なので 1 回の再描画にまとまる
        level.set(f.level);
        wave.set(f.wave);
    });
    std::thread::spawn(move || loop { tx.send(make_frame()); std::thread::sleep(Duration::from_millis(33)); });

    // どのスレッドからでも書ける値
    let engine_load = shared_signal(0u32);
    let w = engine_load.clone();
    std::thread::spawn(move || w.set(42));

    // UI -> エンジン
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<Cmd>();
    let volume = signal(0.8f32);
    let c = cmd_tx.clone();
    effect(move || { let _ = c.send(Cmd::Volume(volume.get())); });

    // タイマー (繰り返しは張り直す) / 窓を閉じる
    set_timeout(Duration::from_secs(1), || eprintln!("1s"));
    set_timeout(Duration::from_secs(60), close_window);

    let on = signal(true);
    let device = signal(0usize);
    let transition = signal(Transition::Crossfade);
    let picked = signal(String::new());

    page().flex().flex_col().gap(10.0).p(16.0)
        .child(heading(move || now_playing.get()))
        .child(label(move || format!("load {}", engine_load.get())))
        .child(progress_bar(move || 0.3))
        .child(primary_button("再生/一時停止").on_click(move |_| { let _ = cmd_tx.send(Cmd::PlayPause); }))
        .child(toggle_button(on, "ループ"))
        .child(button("ファイルを開く…").on_click(move |_| {
            if let Some(p) = rfd::FileDialog::new().add_filter("audio", &["mp3", "flac"]).pick_file() {
                picked.set(p.display().to_string());
            }
        }))
        .child(slider(volume, 0.0, 1.0).w(200.0))
        .child(switch(on))
        .child(div().flex().flex_row().items_start()
            .child(select(device, vec![(0, "既定の出力".into()), (1, "USB DAC".into())]).w(200.0))
            .child(radio_group(transition, vec![(Transition::Cut, "カット".into()), (Transition::Crossfade, "クロスフェード".into())])))
        // メーター: 高さを dyn_style で
        .child(div().w(14.0).h(120.0).bg(Color::from_rgb(0x222222)).flex().flex_col().justify_end()
            .child(div().w_full().bg(Color::from_rgb(0x22c55e))
                .dyn_style(move |s| s.h(pct(level.get()[0].clamp(0.0, 1.0) * 100.0)))))
        // 波形: 動的な path
        .child(svg().w(400.0).h(120.0).view_box(0.0, 0.0, 400.0, 120.0)
            .child(svg::path(move || wave.with(|w| {
                let mut p = BezPath::new();
                for (i, v) in w.iter().enumerate() {
                    let pt = (i as f64 * 400.0 / (w.len() - 1) as f64, 60.0 - *v as f64 * 55.0);
                    if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
                }
                p
            })).stroke(Color::from_rgb(0xf59e0b)).stroke_width(1.5).fill_none()))
}
```

上の断片は、型定義 (`Frame` / `Cmd` / `Transition` / `make_frame`) を足しただけで `player-spike/examples/cheatsheet.rs` としてビルドが通り、4 秒起動して落ちないことを確認した (`cargo run --release --example cheatsheet`)。完全版のサンプルは `player-spike/src/main.rs`。

ソースを読んだだけでコンパイルしていない API:
- `on_grab(|g: &GrabEvent| match g.phase { GrabPhase::Start | GrabPhase::Move => ..., _ => ... })` (ドラッグ)
- `request_frame(|now: Instant| ...)`
- `gpu_canvas::<T: GpuPaint>(move || props)` (`GpuPaint { type Props: PartialEq; fn new(&GpuInit) -> Self; fn render(&mut self, &Props, &mut GpuFrame) }`。本体の `src/anti-webui/examples/gpu_canvas.rs` が完全な例)
- `dialog(open: Fn() -> bool, on_dismiss: Fn(), content: Fn() -> V)`、`list_box(Signal<T>, Vec<(T, String)>)`、`virtual_list(len_fn, row_height, row_fn)`

## レスポンシブ (窓の大きさに合わせる) に使える API

2026-12-10 に rev `92f70e2` のソース (`anti-webui-core/src/view.rs`, `layout.rs`, `svg.rs`, `anti-webui-style/src/styled.rs`, `anti-webui-app/src/lib.rs`, `anti-webui-macos/src/state.rs`) と docs/design/03-layout.md で調べ、`src/ui.rs` で使ったもの。

| 欲しいもの | AntiWebUI | 状態 |
|---|---|---|
| 窓の大きさの signal / リサイズイベント | **無い**。代わりに要素の **`.on_resized(\|w, h\| ...)`** (論理 px。最初に大きさが付いたときと変わるたびに、描く前に呼ばれる)。`page()` (= `size_full`) に付ければ窓の大きさになる | **[確認]** 起動時・`--size`・osascript でのリサイズで呼ばれた |
| メディアクエリ | **無い**。`on_resized` で構成 (ブレークポイントの判定結果) を `signal` に入れ、`dyn_style(\|s\| if ... { s.hidden() } else { s })` で切り替える。値が同じなら set しない (`set_if`) ので、境目をまたいだときだけ effect が走る | **[確認]** |
| パーセント / 比率 | `w_full()` / `h_full()` / `size_full()` / `.w(pct(50.0))`、`flex_1()` (= CSS `flex: 1 1 0%`)、`flex_basis`、`aspect_ratio`、`min_w` / `max_w` / `min_h` / `max_h` | **[確認]** |
| 折り返し・向きの切り替え | `flex_wrap()`、`flex_row()` / `flex_col()` は `dyn_style` の中でも使える (静的なスタイルの上に重なる層。順は sheet → base → dynamic → hover …) | **[確認]** |
| 隠す | `hidden()` (= `display: none`。中身はレイアウトも描画もされない。`Node::visible` が false になる) | **[確認]** |
| 窓全体の拡大 (zoom) | **無い** (Scale は DPI だけ)。文字は `dyn_style` で `text_size(size * 倍率)` を自分で掛ける。標準部品 (button / select / slider) の大きさは変わらない | **[確認: ソース]** |
| 最小の窓サイズ | **無い** (`App` は `size` / `fullscreen` / `decorations` だけ。macOS 版は `NSWindow` を作るだけで `contentMinSize` を付けない)。macOS は `objc2-app-kit` で `NSApplication::sharedApplication(mtm).windows()` の各窓に `setContentMinSize` を呼んだ (root を作った後の `set_timeout(Duration::ZERO, ..)` の中で) | **[確認]** macOS。Windows は未対応 |
| 窓の大きさを後から変える | 公開 API は無い (`anti-webui-macos` の `testing::resize` は試験用で、`anti_webui` からは再公開されていない)。検証は osascript (`System Events` で `set size of window 1`) で行った | **[確認]** |

ハマりどころ:

- **flex の項目の `min-height: auto`**: `flex_1()` で伸ばす項目は、主軸の最小サイズを指定していないと中身の最小サイズより縮まない (CSS と同じ)。`svg()` は大きさの指定が無いと **300×150 を中身の大きさにする** ので、縦の列で `flex_1()` にした svg が 150 px より縮まない。`min_h(16.0)` のように明示し、親の列にも `min_h(0.0)` を付ける
- **`svg()` に `view_box` を付けなければ座標は論理 px** なので、`on_resized` で受けた大きさで path を作れば幅いっぱいに描ける (view_box を付けると縦横比を保って縮む。ハマりどころ 5)。`svg::line` の座標や `svg::text` の `.at` は静的なので、大きさで変わる線は `svg::path(クロージャ)`、文字は `svg::group().dyn_transform(...)` の中に置く
- `on_resized` で signal を変えるとレイアウトがやり直しになるが、1 フレームの中で最大 4 回まで回して描く前に収める (`Ui::update_layout_and_reports`)。大きさを決める側 (svg) の大きさをその signal から決めるとループするので、大きさはレイアウト (`flex_1` / `w_full`) に任せ、signal は描く中身にだけ使う
- 試験 (`Ui::new` + `WindowEvent::Resized`) でも `on_resized` は呼ばれるので、窓の大きさごとの構成を単体テストできる (`ui::tests::layout_follows_window_size`)

## やっていないこと / 出来なかったこと

- 実際のマウス・キーボードでの操作 (ボタンを押す、スライダーをドラッグ、select を開く、ファイルダイアログを開く)。描画結果はフレームのダンプ (PNG) で確認した。
- GPU 負荷・消費電力の計測、窓が隠れているときの動き、Retina (scale 2) での負荷。この機械の表示は scale 1.0 だった。
- Windows の実機でのビルド (リンク) と実行。
- `gpu_canvas` で波形を描く版との負荷比較。
