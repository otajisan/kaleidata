# Architecture Decision Records

kaleidata の設計判断を記録する場所です。ライブラリの選定、ChartSpec の形式の変更、設計原則に関わる変更は、ここに ADR を書いてから実装します。

## 書き方

1. [template.md](template.md) をコピーして `NNNN-<kebab-case-title>.md` を作る。番号は既存の最大の番号に 1 を足した 4 桁の数字にする
2. ステータスを `Proposed` にして PR を出す。議論は PR で行う
3. 合意したら `Accepted` にしてマージする

## ステータス

| ステータス | 意味 |
|---|---|
| Proposed | 提案中。PR で議論している |
| Accepted | 採用済み。実装はこの内容に従う |
| Superseded by NNNN | 後の ADR で置き換えた。本文は書き換えず、置き換えた ADR へのリンクを足す |
| Deprecated | 廃止した。理由を追記する |

採用済みの ADR の本文は書き換えない。判断を変えるときは新しい ADR を書き、古い ADR のステータスを `Superseded by NNNN` にする（誤字の修正やリンクの追加は可）。

## 一覧

| 番号 | タイトル | ステータス |
|---|---|---|
| [0001](0001-browser-only-processing.md) | データはブラウザの中だけで処理する | Accepted |
| [0002](0002-wasm-build-tool.md) | WASM のビルドに wasm-bindgen-cli を直接使う | Accepted |
| [0003](0003-rendering-library.md) | 描画ライブラリに Apache ECharts を使い、アダプター経由でだけ呼ぶ | Accepted |
| [0004](0004-chartspec-and-chartrule.md) | ChartSpec の形式と ChartRule trait | Accepted |
| [0005](0005-table-representation.md) | Table は arrow-rs を使わず、独自の列指向で持つ | Accepted |
| [0006](0006-text-encoding.md) | 文字コードの判定はコアで行い、変換はブラウザの TextDecoder に任せる | Accepted |
| [0007](0007-candidate-ranking.md) | 候補の並び順は、説明できる係数の積と種類の分散で決める | Accepted |
| [0008](0008-wasm-size.md) | WASM のサイズは名前セクションを消して減らし、CI で上限を確かめる | Accepted |
| [0009](0009-auto-aggregation.md) | 集計方法は列の性質から選び、折れ線の時間の粒度は点の数から選ぶ | Accepted |
| [0010](0010-histogram.md) | ヒストグラムの bin は Sturges の規則ときりのよい幅で決め、範囲の終わりは x2 チャネルで渡す | Accepted |
| [0011](0011-boxplot.md) | 箱ひげ図の統計量はコアで計算し、ChartSpec には箱の行と外れ値の行を並べて渡す | Accepted |
| [0012](0012-wasm-size-budget.md) | WASM のサイズの上限を 130,000 B に上げる | Accepted |
| [0013](0013-series.md) | 色で系列を分ける棒と折れ線は、既存の種類に color チャネルを足して表し、積み上げはコアが決める | Accepted |
| [0014](0014-bubble.md) | バブルチャートは散布図に size チャネルを足して表し、大きさは面積で値を表す | Accepted |
| [0015](0015-treemap.md) | ツリーマップは treemap の種類として足し、内側の階層は detail チャネルで表す | Accepted |
| [0016](0016-omitted-candidates.md) | 上限で打ち切った候補は作らずに数え、ChartRule::candidates の戻り値で返す | Accepted |
| [0017](0017-nested-json.md) | ネストした JSON はパスの列に展開し、行の中の配列は文字列のまま残す | Accepted |
| [0018](0018-export.md) | 書き出しは画面のグラフを写さず、固定の大きさで描き直す | Accepted |
| [0019](0019-themes.md) | テーマは 3 つの決まったものから選び、ChartSpec には色を入れない | Accepted |
| [0020](0020-rebuild.md) | 列と集計方法を指定してグラフを作り直し、表は Worker のメモリに残す | Accepted |
| [0021](0021-chart-edit.md) | 見た目の編集は ChartSpec の外に持ち、データの編集はコアで作り直す | Accepted |
| [0022](0022-export-html.md) | HTML は ECharts 入りのビューアーと ChartSpec を 1 つのファイルにまとめ、CSP で通信を止める | Accepted |
| [0023](0023-bulk-export.md) | 一括の書き出しは UI スレッドで 1 件ずつ描き、fflate で zip にまとめる | Accepted |
| [0024](0024-hosting-and-headers.md) | 公式サイトは Cloudflare で公開し、HTTP ヘッダーは 1 か所の定義から作る | Accepted |
| [0025](0025-serve.md) | 単一バイナリは axum で配信し、Web アプリをビルド時に埋め込む | Accepted |
| [0026](0026-ui-design-and-initial-theme.md) | 画面はデザイントークンと OS のフォントで作り、最初のテーマは OS の設定に合わせる | Accepted |
| [0027](0027-cli-analyze.md) | CLI の analyze は、ブラウザと同じ形の JSON を出し、エラーには種類だけを出す | Accepted |
| [0028](0028-cli-html.md) | CLI の HTML は、Web のビルドが作る雛形を Web と同じように埋めて書き出す | Accepted |
| [0029](0029-no-ads-sponsor-link.md) | 開発の支援は寄付のリンクだけで受け、広告やトラッキングを入れない | Accepted |
| [0030](0030-cli-input-limit.md) | CLI の入力は既定で 128 MB までにし、`--max-input-mb` で変えられるようにする | Accepted |
| [0031](0031-no-server-worker.md) | サーバーワーカーモードは入れず、ブラウザに収まらないデータは CLI で扱う | Accepted |
