# <表示名> (`<名前>`) の作曲ルール

新しいジャンルの文書の雛形 (docs/compose_parallel.md)。`docs/genres/<名前>.md` に写して埋める。既存の 14 ジャンルは docs/genres.md の
節のまま (動かさない)。docs/genres.md の冒頭の表・docs/metrics.md には書き足さない (並行の作業と衝突するため)。

- 実装: `crates/compose/src/compose/genre/<名前>.rs` (`seed_salt`: 統括が割り当てた番号)
- テストと基準: `crates/compose/src/compose/tests/genre/<名前>.rs`、曲全体を描画するテストは `tests/render/genre/<名前>.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/<名前>.txt`

## 1. テンポ・拍子・キー

生成テンポの範囲と出典、既存のジャンルとの重なり (`next_genre` の重ねる繋ぎ)。スケールの重みと明るさの設定で使うスケール。

## 2. 曲構成

系統 (`Family`)・構成の型 (`Shape`)・セクションの長さ・山と谷。

## 3. コード進行

## 4. ドラム

## 5. ベースライン

## 6. メロディ / リード

## 7. 音色・編成

使う音源・プリセット・キット。新しく足したもの。

## 8. 単調さ回避

## 9. 検証と実測

作業中の検査 (作曲だけ・このジャンルの描画)、基準 (`LIMITS`) の値と理由、計測レポートの値。日付と条件を付ける。

## 10. 出典
