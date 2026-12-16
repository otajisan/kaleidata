# 0004. ChartSpec の形式と ChartRule trait

- ステータス: Accepted
- 日付: 2026-12-14
- 関連 Issue: #8

## 背景

コアは描画ライブラリを知らない（ADR-0003）。そのため、コアの出力として、ライブラリに依存しないグラフの定義（ChartSpec）が必要になる。ChartSpec は WASM の境界と Worker の境界を越え、将来は書き出し（JSON）や CLI でも使う。

また、グラフの種類ごとの「成立条件」と「作り方」をどう書くかを決める必要がある。成立条件がコードに散らばると、「表現できるものだけを見せる」という原則を守れなくなる。

## 決定

### ChartSpec

`kaleidata-core` の `spec` モジュールに置く。JSON の形は次のとおり。

```json
{
  "spec_version": 1,
  "kind": "bar",
  "encodings": [
    { "channel": "x", "field": 0, "measure": "nominal" },
    { "channel": "y", "field": 1, "measure": "quantitative", "aggregate": "sum" }
  ],
  "data": {
    "fields": ["category", "amount"],
    "columns": [["a", "b"], [1.5, 2.0]]
  }
}
```

- **バージョン付き**: `spec_version`（現在は 1）を必須にする。互換性のない変更をするときは番号を上げ、ADR を書く
- **ライブラリ非依存**: 色・軸の書式・アニメーションなど、見た目の細部は持たない。持つのは「どのデータを、どのチャネルに、どの尺度で割り当てるか」だけ。見た目はアダプターとテーマ（M3）が決める
- **列指向のデータ**: `data` は列ごとの配列で持つ。コアが集計・サンプリングした後の、描画に必要な分だけを入れる（10 万行をそのまま渡さない）
- **列は番号で参照**: `encodings[].field` は `data.fields` の番号。名前は表示用で、ロジックでは使わない
- **enum は snake_case の文字列**: `kind`、`channel`、`measure`、`aggregate`。Rust 側の `#[non_exhaustive]` は、Rust の API の互換のため（利用側の `match` が網羅を前提にしない）であり、JSON の前方互換は守らない（知らない値は Rust のデシリアライズではエラーになる）。JSON の前方互換は `spec_version` と、フロントが知らない `kind` を表示しないことで担保する
- **値**: `null`・真偽値・有限の数値・文字列のいずれか。JSON には NaN と無限大がないため、コアは `Value::number` で `null` に置き換える。±2^53 を超える整数は数値では正確に表せないので文字列で持つ。日時は ISO 8601 の文字列で持つ
- **不変条件の検証**: `fields` と `columns` の数が同じ、各列の長さが同じ、`encodings[].field` が範囲内、`spec_version` が一致、数値がすべて有限、を `ChartSpec::validate()` で確認する。外から受け取った ChartSpec（WASM の境界やファイル）は、使う前に必ず通す。同じチャネルの重複や、`measure` と実データの一致は検証しないので、アダプターはそれを前提にしない
- **信頼しない文字列**: `fields` の列名と値の文字列は、ユーザーのデータそのもの。フロントはテキストとして描画し、HTML として組み立てない（ECharts の HTML の formatter などに連結しない）

### ChartRule

グラフの種類ごとに 1 つ、次の trait を実装する（`rule` モジュール）。

```rust
pub trait ChartRule {
    fn kind(&self) -> ChartKind;
    /// スキーマだけを見て、成立しうる列の割り当てを列挙する
    fn candidates(&self, schema: &Schema) -> Vec<Binding>;
    /// 実データから ChartSpec を作る。表現できなければ理由を返す
    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable>;
}
```

- 判定は 2 段階にする。`candidates` はスキーマ（型・カーディナリティ・欠損率）だけで安く絞り込み、`build` は実データで最終判断する
- `Binding` はチャネルから列番号への対応（`{"channels": {"x": 0, "y": 2}}`）
- `Unrepresentable` は理由の種類（`too_many_categories` など）と数値だけを持ち、列は番号で参照する。ユーザーのデータ（値や列名）を含めない（ADR-0001）。理由はデバッグ用の一覧にだけ表示し、ログには出さない
- ユーザーのデータを持つ型（`Value`、`Column`、`ChartData`、`ColumnProfile`）の `Debug` は手書きにして、中身を出さない。`{:?}` やパニックのメッセージからデータが漏れないようにするため
- 成立条件（必要な列の型と数、カーディナリティの上限、欠損率の上限など）は、rule の中に宣言的にまとめる。宣言の具体的な形は M2 で決める
- **並び順は rule と分ける**: 候補のスコアづけは別の関数（M2）で行う。rule は「描けるか」と「どう描くか」だけを決める

### スキーマとテーブル

- `Schema` は行数と、列ごとの `ColumnProfile`（名前・物理型 `DataType`・尺度 `MeasureType`・カーディナリティ・欠損率）を持つ。列の番号は `columns` の中の位置で、別に番号を持たない（二重に管理しない）
- `Table` は M0 では列ごとの `Vec<Option<T>>` を持つ最小の実装にする。Apache Arrow（`arrow-rs`）に切り替えるかは、M1 で WASM のサイズを測ってから決める

## 結果

- フロントは ChartSpec の JSON だけを前提にアダプターを書ける。`spec_version` を確認し、知らないバージョンや知らない `kind` は表示しない
- WASM の境界で ChartSpec を受け取る API を作るときは、`validate()` を通してから使う
- JSON の形は `crates/core/tests/spec_format.rs` のテストで固定する。形を変えるとテストが落ちるので、意図した変更なら ADR を更新する
- 新しいグラフの種類は、`ChartKind` の追加・rule の実装・アダプター・テストで完結する
- `serde`（derive）をコアの依存に加える。ライセンスは MIT OR Apache-2.0。`serde_json` はテストでだけ使う

## 関連

- `ChartRule::candidates` の戻り値は、[ADR-0016](0016-omitted-candidates.md) で、打ち切った候補の数も持つ `Candidates` に変えた
