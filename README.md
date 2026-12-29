# kaleidata

JSON / CSV / TSV などのデータをブラウザにドラッグ&ドロップするだけで、そのデータで描けるグラフを網羅的に生成し、ギャラリーとして並べる可視化ツールです。並んだ候補から使えるものを選び、PNG / SVG / HTML / JSON で書き出せます。

![サンプルの CSV から kaleidata が並べたグラフのギャラリー](docs/images/gallery.png)

**すぐに使う: https://kaleidata.morningcode.workers.dev**

自分の PC やサーバーでも動かせます（[手順](docs/self-hosting.md)）。

```bash
docker run --rm -p 127.0.0.1:8080:8080 ghcr.io/otajisan/kaleidata
```

## 特徴

- **データを預からない**: データはブラウザの中（Rust/WASM、Web Worker）だけで処理します。データやその一部をサーバーに送りません。
- **表現できるものだけを見せる**: グラフの種類ごとに成立条件を判定し、描けるものだけをギャラリーに並べます。
- **誰でも立てられる**: 静的ファイル一式、単一バイナリ、Docker のどれでも[セルフホスト](docs/self-hosting.md)できます。
- **規模で壊れない**: 重い処理は UI スレッドの外で行い、大きなデータは集計・サンプリングしてから描画します。

## できること

- **読み込み**: CSV・TSV・JSON・NDJSON（50 MB まで）。区切り文字、文字コード（UTF-8 / Shift_JIS）、ヘッダーの有無は自動で判定します。ネストした JSON は `user.name` のような列に展開します。手元にファイルがなくても、「サンプルデータで試す」で合成データを読み込めます。
- **ギャラリー**: 描けるグラフを、見やすそうなものから並べます。グラフの種類で絞り込めます。描けなかった候補は、理由を一覧で確かめられます。
- **編集**: タイトル・軸の名前・凡例・色と、使う列・集計方法を変えられます。テーマはライト・ダーク・色覚に配慮した配色の 3 つで、最初は OS の設定（ライト / ダーク）に合わせます。
- **書き出し**: PNG・SVG・HTML・JSON。選んだグラフ（または表示中の全件）は、zip か 1 つの HTML にまとめて保存できます。HTML はオフラインで開けます。
- **コマンドライン**: `kaleidata analyze data.csv` で、ブラウザを使わずに、描けるグラフの定義（JSON）を出せます。`--format html` を付けると、すべてのグラフをオフラインで開ける HTML にまとめます。中身はブラウザと同じ処理です。読み込む入力は既定で 128 MB までで、`--max-input-mb` で変えられます（[使い方](docs/self-hosting.md#コマンドラインでグラフの定義を出す)）。

## ロードマップ

M5 まで終わっています。

| マイルストーン | 内容 |
|---|---|
| M0 基盤整備 | モノレポ、ライセンス、CI、設計判断の記録（ADR） |
| M1 MVP | CSV / TSV / JSON の読み込みと型推定、基本 6 種のグラフのギャラリー、PNG 書き出し |
| M2 判定エンジンと網羅 | 宣言的な成立条件、候補の列挙、グラフの種類の追加、並び順 |
| M3 書き出しと仕上げ | SVG / HTML / JSON の書き出し、一括 zip、テーマ、簡易編集 |
| M4 公開とセルフホスト | 静的ホスティングでの公開、Docker / 単一バイナリのリリース |
| M5 大規模データ（任意） | CLI（`kaleidata analyze` ほか）。データをサーバーに送って処理するサーバーワーカーは、入れないことにした（[ADR-0031](docs/adr/0031-no-server-worker.md)） |

進み具合は [マイルストーン](https://github.com/otajisan/kaleidata/milestones) を参照してください。

## 開発

開発の前提と規約は [CLAUDE.md](CLAUDE.md) にまとめています。

必要なもの:

- Node.js 24 以上、pnpm（版は `package.json` の `packageManager` で固定）
- Rust（rustup。版は `rust-toolchain.toml` で固定）
- wasm-bindgen-cli（版は `Cargo.lock` の wasm-bindgen と同じにする。[ADR-0002](docs/adr/0002-wasm-build-tool.md)）

```bash
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

```bash
pnpm install
pnpm build:wasm   # Rust をビルドし、apps/web/generated/wasm にバインディングを出力
pnpm dev          # 開発サーバー（apps/web）
pnpm lint         # Prettier + ESLint
pnpm typecheck    # svelte-check
pnpm test         # Vitest
pnpm test:e2e     # Playwright（初回は pnpm --filter @kaleidata/web exec playwright install chromium）
pnpm build        # 静的ファイルを apps/web/build に出力
cargo run --release -p kaleidata-cli -- serve   # ビルドした Web アプリを単一バイナリで配信
```

公式サイトの公開とリリースの手順は [docs/deploy.md](docs/deploy.md) にあります。

## 支援

kaleidata が役に立ったら、[GitHub Sponsors](https://github.com/sponsors/otajisan) で開発を支援できます。画面の下の「開発を支援」からも開けます。

kaleidata には、広告・アクセス解析・トラッキングを入れません。支援の受け付けは、寄付のサイトへのリンクだけにしています（[ADR-0029](docs/adr/0029-no-ads-sponsor-link.md)）。

## ライセンス

次のどちらかを選んで利用できます。

- Apache License, Version 2.0（[LICENSE-APACHE](LICENSE-APACHE)）
- MIT License（[LICENSE-MIT](LICENSE-MIT)）

特に断りのない限り、このプロジェクトへのコントリビューションは、Apache-2.0 ライセンスの定義に従い、追加の条件なしに上記のデュアルライセンスで提供されたものとみなします。

配布物に含まれるソフトウェアのライセンスは、画面の下の「ライセンス」か `kaleidata licenses` で読めます。
