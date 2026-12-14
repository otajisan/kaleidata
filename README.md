# kaleidata

JSON / CSV / TSV などのデータをブラウザにドラッグ&ドロップするだけで、そのデータで描けるグラフを網羅的に生成し、ギャラリーとして並べる可視化ツールです。並んだ候補から使えるものを選び、PNG / SVG / HTML / JSON で書き出せます。

> 現在は開発の初期段階（M0: 基盤整備）です。まだ動く画面はありません。

## 特徴

- **データを預からない**: データはブラウザの中（Rust/WASM、Web Worker）だけで処理します。データやその一部をサーバーに送りません。
- **表現できるものだけを見せる**: グラフの種類ごとに成立条件を判定し、描けるものだけをギャラリーに並べます。
- **誰でも立てられる**: 静的ファイル一式、単一バイナリ、Docker のどれでもセルフホストできることを目指します。
- **規模で壊れない**: 重い処理は UI スレッドの外で行い、大きなデータは集計・サンプリングしてから描画します。

## ロードマップ

| マイルストーン | 内容 |
|---|---|
| M0 基盤整備 | モノレポ、ライセンス、CI、設計判断の記録（ADR） |
| M1 MVP | CSV / TSV / JSON の読み込みと型推定、基本 6 種のグラフのギャラリー、PNG 書き出し |
| M2 判定エンジンと網羅 | 宣言的な成立条件、候補の列挙、グラフの種類の追加、並び順 |
| M3 書き出しと仕上げ | SVG / HTML / JSON の書き出し、一括 zip、テーマ、簡易編集 |
| M4 公開とセルフホスト | 静的ホスティングでの公開、Docker / 単一バイナリのリリース |
| M5 大規模データ（任意） | CLI、保存しない分散処理のサーバーワーカー |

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
```

## ライセンス

次のどちらかを選んで利用できます。

- Apache License, Version 2.0（[LICENSE-APACHE](LICENSE-APACHE)）
- MIT License（[LICENSE-MIT](LICENSE-MIT)）

特に断りのない限り、このプロジェクトへのコントリビューションは、Apache-2.0 ライセンスの定義に従い、追加の条件なしに上記のデュアルライセンスで提供されたものとみなします。
