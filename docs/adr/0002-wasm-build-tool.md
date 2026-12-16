# 0002. WASM のビルドに wasm-bindgen-cli を直接使う

- ステータス: Accepted
- 日付: 2026-12-14
- 関連 Issue: #5

## 背景

`kaleidata-wasm` を `wasm32-unknown-unknown` 向けにビルドし、`apps/web` から import できる JS バインディングを作る必要がある。手段は主に次の 2 つで、どちらにするかを M0 で決めることになっていた。

満たしたいこと:

- CI と手元で同じ結果になること（ツールの版を固定できる）
- 出力先・ターゲット（ES モジュール）を自由に決められること。Web Worker から読み込む前提
- 依存やツールを増やしすぎないこと

## 検討した選択肢

### A. wasm-pack

- 良い点: `cargo build` と `wasm-bindgen` の実行、`package.json` の生成、wasm-opt の実行までを 1 コマンドで行える。情報が多い
- 悪い点: 内部で使う wasm-bindgen-cli の版を、必要に応じて自動でダウンロードする。版の固定や、ネットワークのない環境での再現が読みにくい。npm パッケージとして公開する前提の機能（`package.json` の生成など）は、このリポジトリでは使わない。rustwasm organization の終了（2025 年）以降、wasm-pack はメンテナンスの体制が変わっている

### B. cargo build ＋ wasm-bindgen-cli（直接）

- 良い点: やることが 2 つのコマンドだけで、中身が見える。wasm-bindgen-cli の版を `Cargo.lock` の wasm-bindgen と同じ版に固定し、スクリプトで一致を確認できる。wasm-bindgen 本体は現在も活発にメンテナンスされている
- 悪い点: wasm-opt によるサイズの最適化など、wasm-pack が自動でやることは自分で足す必要がある。wasm-bindgen-cli を別途インストールする必要がある

## 決定

B を採用する。`scripts/build-wasm.sh`（`pnpm build:wasm`）が次を行う。

1. `Cargo.lock` から wasm-bindgen の版を読み、インストール済みの wasm-bindgen-cli の版と一致するかを確認する。一致しなければ、インストールのコマンドを表示して失敗する
2. `cargo build --locked --release --target wasm32-unknown-unknown -p kaleidata-wasm`（`--dev` で debug ビルド）
3. `wasm-bindgen --target web` で、`apps/web/generated/wasm/` に ES モジュールのバインディングを出力する

出力先は `src` の外に置き、git に入れない。`apps/web` からは `package.json` の `imports` の `#wasm` で参照する（svelte-check が生成物の JS を型チェックしないように）。

## 結果

- 開発者と CI は `cargo install wasm-bindgen-cli --version <Cargo.lock の版> --locked` を事前に実行する
- wasm-bindgen の版を上げるときは、`Cargo.lock` の更新と、手元・CI の wasm-bindgen-cli の更新を同じ PR で行う
- `--target web` の出力は、ブラウザでは `.wasm` を `import.meta.url` からの相対パスで取得し、Node（Vitest）では `initSync` にバイト列を渡して読み込める
- wasm-opt（binaryen）によるサイズの最適化は、WASM が大きくなってきた段階で別途検討する。現時点の `.wasm` は 20 KB

## 関連

- サイズの最適化は [ADR-0008](0008-wasm-size.md) で決めた
