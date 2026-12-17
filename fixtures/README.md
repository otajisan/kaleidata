# fixtures

テスト用のサンプルデータです。すべて手で作った合成データで、実在の人物・組織・業務のデータは含みません。業務データや個人情報は追加しないでください。

| パス | 内容 |
|---|---|
| `csv/sales.csv` | ヘッダーあり、カンマ区切り。文字列・整数・小数・日付の列 |
| `csv/sales.tsv` | `sales.csv` と同じ内容のタブ区切り |
| `csv/semicolon.csv` | セミコロン区切り（小数点にカンマを使う地域の形式） |
| `csv/no_header.csv` | ヘッダーなし |
| `csv/quoted.csv` | 引用符で囲んだセル（区切り文字・改行・引用符を含む）、空のセル |
| `csv/ragged.csv` | 行ごとに列数が違う。空行を含む。ヘッダーに空・重複の列名がある |
| `csv/japanese.csv` | 日本語の列名と値（UTF-8、BOM つき） |
| `csv/header_only.csv` | ヘッダーだけでデータ行がない |
| `csv/towns.csv` | 架空の町ごとの面積・人口・所得（数値 3 列。バブルチャートの確認用） |
| `csv/many_numbers.csv` | 数値 12 列 × 8 行の機械的な値（候補が上限で打ち切られることの確認用） |
| `csv/hostile_names.csv` | HTML タグや ECharts のテンプレート記法（`{a\|b}`）を含む列名と値。HTML として解釈されないことの確認用 |
| `encoding/utf8_bom.csv` | UTF-8（BOM つき） |
| `encoding/shift_jis.csv` | Shift_JIS（CP932。半角カナ・機種依存文字・2 バイト目が `\` の文字を含む）、CRLF |
| `encoding/utf16le.tsv` | UTF-16LE（BOM つき）のタブ区切り。Excel の「Unicode テキスト」と同じ形式 |
| `json/objects.json` | オブジェクトの配列。キーの欠け・`null`・エスケープを含む |
| `json/arrays.json` | 配列の配列（1 行目がヘッダー） |
| `json/scalars.json` | 数値の配列 |
| `json/mixed_cells.json` | 2^53 を超える整数、セルの中の配列・オブジェクト、日本語のキー |
| `json/nested.json` | ネストしたオブジェクト、行の中の配列、オブジェクトの代わりの `null` |
| `json/events.ndjson` | NDJSON（1 行に 1 つのオブジェクト）。ネストと空行を含む |
