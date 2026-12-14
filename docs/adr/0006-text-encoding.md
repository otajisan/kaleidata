# 0006. 文字コードの判定はコアで行い、変換はブラウザの TextDecoder に任せる

- ステータス: Accepted
- 日付: 2026-12-15
- 関連 Issue: #23

## 背景

日本語の CSV は Shift_JIS で保存されていることが多い（Excel の「CSV（コンマ区切り）」など）。M1 では UTF-8 と Shift_JIS を自動で判定し、UTF-8 の文字列にしてから読み込む。Excel の「Unicode テキスト」は BOM つきの UTF-16LE なので、これも読めると助かる。

Rust で変換まで行う定番は `encoding_rs`。ADR-0005 と同じ条件（`opt-level = "s"`、LTO、`wasm-opt` なし）で、ADR-0005 の構成 A に Shift_JIS の変換（`SHIFT_JIS.decode_without_bom_handling`）だけを足して測ると、次のようになった。

| 構成 | `.wasm` | gzip -9 |
|---|---:|---:|
| ADR-0005 の構成 A | 96 KiB | 42 KiB |
| A ＋ `encoding_rs`（Shift_JIS のみ使用） | 253 KiB | 165 KiB |

`encoding_rs` は内部で全エンコーディングを 1 つの enum で扱うため、Shift_JIS しか使わなくても他の CJK の変換表まで WASM に入る。

一方、ブラウザ（と Node.js）の `TextDecoder` は WHATWG Encoding Standard の全エンコーディング（`shift_jis`、`utf-16le` など）を標準で変換できる。

## 検討した選択肢

### A. 判定も変換も Rust（`encoding_rs`）

- 良い点: コアだけで完結する。CLI・サーバーワーカーと同じコードで動く
- 悪い点: WASM が gzip 後で約 4 倍（+123 KiB）になる

### B. 判定も変換も TypeScript（Worker で `TextDecoder`）

- 良い点: WASM のサイズに影響しない
- 悪い点: 判定のロジックが TypeScript に入り、CLI・サーバーワーカー（ネイティブ）で同じ判定を使えない

### C. 判定は Rust のコア、変換は呼び出し側

- 良い点: 判定のロジックはコアの 1 か所だけ。判定にはバイト列の構造を見るだけで変換表が要らないので、WASM はほとんど増えない。変換はブラウザでは `TextDecoder`、ネイティブでは `encoding_rs`（サイズの制約がない）を使える
- 悪い点: 変換がコアの外に出るので、呼び出し側ごとに変換の処理を書く。WASM の境界をバイト列と文字列で 2 回またぐ（コピーが 1 回増える）

## 決定

C を選ぶ。

- `kaleidata-core` の `detect_encoding` がバイト列から文字コードを判定する。対象は UTF-8（BOM の有無）、Shift_JIS、UTF-16LE / UTF-16BE（BOM があるときだけ）
- 判定は次の順に行う
  1. BOM があればそれに従う（UTF-16 は、奇数の長さや対になっていないサロゲートを「一部の文字を読めない」として報告する）
  2. UTF-8 として正しければ UTF-8（入力はファイル全体なので、末尾で途切れた文字も正しくないものとして数える）
  3. Shift_JIS のバイトの並びとして正しければ Shift_JIS
  4. どちらでもなければ、正しくないバイトの並びが少ない方を選び、「一部の文字を読めない」ことを結果に含める
- 判定結果は WHATWG のラベル（`utf-8`、`shift_jis`、`utf-16le`、`utf-16be`）で返し、Worker は `TextDecoder` で変換する。読めないバイトは置換文字（U+FFFD）にする
- ネイティブ（CLI・サーバーワーカー、M5）では、同じ判定結果を使って `encoding_rs` で変換する

## 結果

- `kaleidata-core` に `encoding_rs` を入れない（WASM 向けのビルドでは）。ネイティブ向けに入れるときは、cargo の feature で WASM から外す
- 変換を UI スレッドで行わない。`TextDecoder` は Worker の中で呼ぶ
- 判定の対象を増やす（EUC-JP など）ときは、コアの判定に足し、WHATWG のラベルを返す
- 次のときに見直す: `encoding_rs` が使うエンコーディングだけを WASM に入れられるようになったとき
