# CLAUDE.md — kaleidata

このファイルは Claude Code がこのリポジトリで作業するときの前提です。ここに書いた原則・構成・コマンドが実態とずれたら、同じ PR でこのファイルも更新してください。

## プロジェクト概要

kaleidata は、JSON / CSV / TSV などのデータをブラウザにドラッグ&ドロップするだけで、そのデータで描けるグラフを網羅的に生成し、ギャラリーとして並べる OSS の可視化ツールです。ユーザーは並んだ候補から使えるものを目で選び、PNG / SVG / HTML / JSON で書き出します。

- リポジトリ: https://github.com/otajisan/kaleidata
- 公式サイト: https://kaleidata.morningcode.workers.dev
- ロードマップ: GitHub のマイルストーン M0〜M5（下の「ロードマップ」に要約）

## 設計原則（必ず守る）

1. **データを預からない**: ユーザーのデータはブラウザ内（Rust/WASM、Web Worker 上）だけで処理する。データやその一部（列名・統計値・サンプル行を含む）をネットワークに送るコードを書かない。サーバーは静的ファイルを配るだけ。
2. **表現できるものだけを見せる**: グラフの種類ごとに成立条件を判定し、成立しないもの・生成に失敗したものはギャラリーに出さない。理由はデバッグ用の一覧にだけ出す。
3. **誰でも立てられる**: 静的ファイル一式、単一バイナリ、Docker のどれでもセルフホストできる状態を保つ。外部 SaaS への依存を増やさない。
4. **規模で壊れない**: UI スレッドで重い処理をしない。大きなデータは集計・サンプリングしてから描画する。

原則 1 に関わる具体的なルール:
- ファイルの中身・列名・値を `console.log` やエラー報告に出さない（開発用のデバッグログも、マージ前に消す）。
- データや接続情報の扱いを変えるときは、プライバシーポリシー（`apps/web/src/routes/privacy/+page.svelte`）と最終更新日も同じ PR で直す。
- テレメトリ・アクセス解析・外部フォントや CDN の読み込みを足さない。必要になったら ADR を書いて相談する。
- Web アプリには CSP `connect-src 'self'` を設定し、テストで確認する。
- `<meta>` の CSP は Web Worker に効かない（同一オリジンの Worker の CSP は、Worker スクリプト自身のレスポンスヘッダーで決まる）。Worker スクリプトには HTTP ヘッダーで CSP（`apps/web/headers.ts` の `WORKER_CSP`）を付ける。ヘッダーの定義はこのファイルだけに置き、ビルドが `_headers` として出力する。どの配布形態でも、この `_headers` のとおりにヘッダーを付ける（ADR-0024）。Worker のコードでは、ESLint で通信 API（`fetch` など）を禁止している。
- データをサーバーに送って処理するモード（サーバーワーカー）は入れない。ブラウザに収まらないデータは CLI で扱う（ADR-0031）。入れ直すときは、ADR-0031 を置き換える ADR を書く。

## アーキテクチャ

```
[ブラウザ]
  UI (SvelteKit) ──postMessage(Comlink)──▶ Web Worker
                                             └ kaleidata_wasm (Rust → WASM)
                                                読み込み → 型推定 → 候補の列挙と判定 → 集計 → ChartSpec[]
  ギャラリー ◀── ChartSpec ── 描画アダプター (ECharts)
  書き出し: PNG / SVG / HTML / JSON
[サーバー] 静的ファイルの配信のみ
```

- **Rust のコアは描画ライブラリを知らない。** コアの出力は中間表現 `ChartSpec`（JSON にシリアライズできる、ライブラリ非依存のグラフ定義）まで。ECharts の option への変換はフロント側のアダプターが行う。これで描画ライブラリの差し替えや、CLI でのコアの再利用ができる。
- **コアは I/O をしない。** `kaleidata-core` はバイト列や文字列を受け取って結果を返す純粋なライブラリにする。ファイル・ネットワーク・時刻・乱数への直接アクセスは呼び出し側（wasm / cli / server）に置く（サンプリングの乱数はシードを引数で受け取る）。
- **同じコアを 2 か所で使う**: ブラウザ（wasm）と CLI（ネイティブ）。

### グラフの判定と生成

グラフの種類ごとに、次の trait を実装する（`crates/core/src/rule.rs`。形式と理由は ADR-0004、ADR-0016、ADR-0020）:

```rust
pub trait ChartRule {
    fn kind(&self) -> ChartKind;
    /// 必要な列の型と数、使えるチャネルと集計方法（ADR-0020）
    fn conditions(&self) -> &'static Conditions;
    /// スキーマ（列の型・カーディナリティ・欠損率など）から、成立しうる列の割り当てを列挙する。
    /// 上限で打ち切った割り当ての数も返す（ADR-0016）
    fn candidates(&self, schema: &Schema) -> Candidates { /* conditions から列挙 */ }
    /// 実データで ChartSpec を作る。表現できなければ理由つきで Err
    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable>;
}
```

- 成立条件はコードに散らさず、種類ごとの rule に宣言的にまとめる（必要な列の型と数、カーディナリティの上限、欠損率の上限など）。
- 新しいグラフの種類は「rule の追加 ＋ フロントのアダプター ＋ テスト」で完結させる。
- 候補の並び順（見やすそうなものを上位に）はスコア関数で決め、rule とは分ける。

## ディレクトリ構成

```
kaleidata/
├─ Cargo.toml              # Cargo workspace
├─ crates/
│  ├─ core/                # kaleidata-core: 読み込み・型推定・判定・集計・ChartSpec（I/O なし）
│  ├─ wasm/                # kaleidata-wasm: wasm-bindgen のバインディング
│  └─ cli/                 # kaleidata-cli: 単一バイナリ。Web アプリを配信する serve（ADR-0025）と、ファイルからグラフの定義や HTML を出す analyze（ADR-0027、ADR-0028、ADR-0030）。サーバーワーカーは入れない（ADR-0031）
├─ apps/
│  └─ web/                 # SvelteKit (adapter-static) + TypeScript
│     ├─ src/lib/charts/   # ChartSpec → ECharts のアダプター、テーマ、編集、画像の描画
│     ├─ src/lib/worker/   # Web Worker（Comlink）と、そこで動かすコアの API
│     ├─ src/viewer/       # 書き出した HTML の中で動くビューアー（ADR-0022）
│     ├─ headers.ts        # HTTP ヘッダーの定義。ビルドが _headers に出力する（ADR-0024）
│     ├─ wrangler.jsonc    # 公式サイト（Cloudflare）の設定。公開の手順は docs/deploy.md
│     ├─ licenses-plugin.ts # 同梱ソフトウェアのライセンスを licenses.txt に出す Vite プラグイン
│     ├─ viewer-plugin.ts  # ビューアーを 1 つのスクリプトにして virtual:viewer で渡し、CLI 用の HTML の雛形を build/_viewer.json に出す Vite プラグイン（ADR-0028）
│     └─ generated/wasm/   # pnpm build:wasm の出力（git 管理外。#wasm で import）
├─ Dockerfile              # 単一バイナリだけのイメージ。ビルド済みの dist/<arch>/kaleidata を使う
├─ scripts/                # build-wasm.sh など
├─ fixtures/               # テスト用サンプルデータ（M1 で作る。業務データ・個人情報は入れない。合成データのみ）
├─ docs/
│  └─ adr/                 # Architecture Decision Records（0001-xxx.md）
├─ package.json            # pnpm workspace
└─ CLAUDE.md
```

## 技術スタック

| 領域 | 採用 | 備考 |
|---|---|---|
| コア | Rust（stable。版は `rust-toolchain.toml` で固定し、上げるときは同じ PR で `rust-version` も更新する）、`csv`、`serde` / `serde_json` | `arrow-rs` と Polars は WASM のサイズが大きいので、コアでは使わない。使うならネイティブ版（CLI）だけ（ADR-0005） |
| WASM | `wasm-bindgen`、ターゲット `wasm32-unknown-unknown` | ビルドツール（wasm-pack か wasm-bindgen-cli）は M0 で決めて ADR に残す |
| Worker | Web Worker ＋ Comlink | |
| フロント | SvelteKit（adapter-static）、TypeScript（strict）、Vite | |
| 配信サーバー | `axum`、`tokio`、`clap` | `kaleidata-cli` だけで使う。`build.rs` が `apps/web/build` を埋め込む（ADR-0025） |
| 描画 | Apache ECharts | アダプター経由で使う。直接コアに依存させない |
| zip | `fflate` | 同期の API だけを使う。非同期の API は blob の Worker を作り、CSP に止められる（ADR-0023） |
| パッケージ管理 | pnpm（workspace） | Node は LTS |
| テスト | `cargo test`、`proptest`、Vitest、Playwright | |
| CI | GitHub Actions | |
| ライセンス | MIT OR Apache-2.0 | M0 で LICENSE-MIT / LICENSE-APACHE を置く |

## コマンド

前提: Node.js 24 以上と pnpm、rustup（`rust-toolchain.toml` の版が自動で入る）、`Cargo.lock` の wasm-bindgen と同じ版の wasm-bindgen-cli（`cargo install wasm-bindgen-cli --version <版> --locked`。ADR-0002）。

```bash
# Rust
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# WASM のビルド（apps/web/generated/wasm に出力。git 管理外。apps/web からは #wasm で import）
pnpm build:wasm          # release
pnpm build:wasm --dev    # debug
pnpm check:wasm-size     # release の .wasm（gzip 後）がサイズの上限以内かを確かめる（CI の wasm ジョブでも実行）

# Web（lint / typecheck / test / test:e2e は、先に pnpm build:wasm が必要）
pnpm install
pnpm dev                 # WASM を debug ビルドしてから開発サーバーを起動
pnpm lint                # Prettier + ESLint
pnpm typecheck           # svelte-check（警告でも失敗）
pnpm test                # Vitest
pnpm test:e2e            # Playwright（chromium。build + preview に対して実行）。UI が止まる時間を測るテスト（large.svelte.e2e.ts）は、ほかのテストが終わってから単独で流す
pnpm test:e2e --project=timing --no-deps  # 時間を測るテストだけを流す
BASE_URL=<url> pnpm test:e2e  # 起動済みのサーバーや公開した URL に同じ e2e を流す
pnpm test:e2e:cloudflare # Cloudflare のローカル実装に e2e を流す（先に pnpm build が必要）
pnpm build               # WASM を release ビルドしてから、静的ファイルを apps/web/build に出力

# 単一バイナリ（先に pnpm build が必要。Web を変えたら両方をビルドし直す）
cargo run --release -p kaleidata-cli -- serve
cargo run -p kaleidata-cli -- analyze fixtures/csv/sales.csv --pretty   # JSON は Web のビルドなしで動く
cargo run -p kaleidata-cli -- analyze fixtures/csv/sales.csv --format html -o charts.html   # HTML は Web のビルドが要る
bash scripts/measure-cli.sh 100000 1000000   # 合成データで analyze の時間と最大メモリを測る（#100）
```

PR を出す前に、Rust と Web の lint・テストがすべて通ることを確認する。

CI（`.github/workflows/ci.yml`）は、`wasm` ジョブでバインディングを 1 回だけ作り（サイズの上限も確かめる）、`lint` / `typecheck` / `test` / `browser` の各ジョブに渡す。`wasm` を含む 5 つのジョブ名と `identity` は `main` のルールセットの必須チェックなので、名前を変えない（`wasm` が失敗すると他のジョブは skipped になり、skipped は成功として扱われるため、`wasm` も必須にする）。

公式サイトの公開（`.github/workflows/deploy.yml`）は `v*` タグと手動実行だけで動かす。Cloudflare のシークレットは `production` environment にだけ置き、公開するステップだけに渡す（`docs/deploy.md`）。WASM のビルド手順は `.github/actions/build-wasm` にまとめ、ワークフローから共通で使う。

リリース（`.github/workflows/release.yml`）は `v*` タグで動く。各 OS のバイナリ・静的ファイル・Docker イメージを作り、イメージに e2e を流してから、GitHub Release の下書きと GHCR への push まで行う。下書きは人が確かめて公開する。手動で実行すると、何も公開せずにビルドとテストだけを行う。CI の `selfhost` ジョブは、PR ごとに Docker イメージ（中身は単一バイナリ）へ e2e を流す。

## コーディング規約

### Rust
- `kaleidata-core` では `unwrap` / `expect` / `panic!` を使わない（テストは可）。エラーは `thiserror` で型を定義する。
- WASM 境界をまたぐ型は `serde` でシリアライズできるようにし、境界の API は小さく保つ。
- ユーザーのデータ（値・列名）を持つ型は `Debug` を derive せず、中身を出さない実装を手書きする。外から受け取った `ChartSpec` は `validate()` を通してから使う（ADR-0004）。
- 大きなデータのコピーを避ける。列指向で持ち（文字列の列は連続したバッファとオフセット。ADR-0005）、行ごとのアロケーションを増やさない。
- 公開 API には doc コメントを書く。

### TypeScript / Svelte
- `strict: true`。`any` を使わない（やむを得ない場合は理由をコメントに書く）。
- 重い処理は必ず Worker 側に置く。UI 側でデータ全体をループしない。
- ギャラリーのカードは画面に入ったときだけ描画する（IntersectionObserver）。
- 遅延読み込みするモジュールは、`+page.svelte` の `onMount` で先に読み込む。ファイルを読んだあとに通信しないため。

### テスト
- 成立条件の判定には、境界値・欠損・1 列だけ・全列が文字列・空ファイル・巨大なカーディナリティのテストを書く。
- パーサーと型推定には `proptest` を使い、壊れた入力でもパニックしないことを確かめる。
- テストデータは `fixtures/` の合成データだけを使う。

## 操作アカウント

このリポジトリのコミット、PR、Issue はすべて `otajisan` 名義にする。他の人間のアカウント名やメールアドレスを、コミット履歴、PR、Issue、リポジトリ内のファイルに書かない。手元の絶対パス（ホームディレクトリ名を含む）も書かない。

`gh auth switch` は他のリポジトリにも影響するので使わない。

### Claude Code

`.claude/settings.json` の SessionStart フックが、セッションの `GH_TOKEN` を `otajisan` のトークンに設定する。

作業前に `gh api user --jq .login` の結果が `otajisan` であることを確認する。別のアカウントが表示されたら、`gh` と `git push` を実行せず、原因を解消する。

### 手元のターミナル

`git push` はリポジトリの credential helper が `otajisan` を使う。`gh` は次のようにアカウントを指定して実行する。

```sh
GH_TOKEN="$(gh auth token --user otajisan)" gh pr create
```

### IDE

GitHub 連携の既定アカウントを `otajisan` にしてから、PR の作成やレビューを行う。

### clone し直したとき

Git のローカル設定はリポジトリに含まれないので、もう一度設定する。`gh` のパスは環境に合わせる。

```sh
git config --local user.name otajisan
git config --local user.email mtaji@morningcode.io
git config --local user.useConfigOnly true
git config --local --replace-all credential.https://github.com.helper ''
git config --local --add credential.https://github.com.helper '!f() { test "$1" = get || exit 0; token="$(/opt/homebrew/bin/gh auth token --user otajisan)" || exit 1; echo username=otajisan; echo "password=$token"; }; f'
```

このリポジトリは SHA-256 形式なので、`git init` し直す場合は `--object-format=sha256` を付ける。

### CI

`.github/workflows/identity.yml` が PR ごとに次の内容を確認する。

- PR の作成者とコミットの author / committer が許可リストにあること
- PR のタイトルと本文、コミットのメッセージと名義に、Actions シークレット `FORBIDDEN_IDENTITIES` の文字列が含まれないこと

禁止語はリポジトリに書かず、シークレットにだけ登録する。

## 作業の進め方

- セルフホストの手順は `docs/self-hosting.md`、公式サイトの公開とリリースの手順は `docs/deploy.md`。`docs/self-hosting.md` の nginx / Caddy の例は、ヘッダーの定義と合っているかを単体テストで確かめる。
- 作業は GitHub のマイルストーンと Issue に沿って進める。1 つの PR は 1 つの Issue を目安に小さくする。
- ブランチ名: `feat/…`、`fix/…`、`chore/…`、`docs/…`。
- コミットメッセージは Conventional Commits（英語）。コードのコメントも英語。ADR・Issue・PR の説明は日本語でよい。
- 設計判断（ライブラリの選定、ChartSpec の形式変更、原則に関わる変更）は `docs/adr/` に ADR を書いてから実装する。
- 依存クレート・npm パッケージを追加するときは、WASM のサイズとライセンスへの影響を PR に書く。配布物に入るもののライセンスは、ビルドが集めて `licenses.txt` に出す（`apps/web/licenses.ts`）。許可していないライセンスならビルドが失敗するので、配布してよいか確かめてから `ALLOWED` に足す。
- Rust の版を上げるときは、標準ライブラリのライセンス（`apps/web/rust-std-licenses.txt`）に変わりがないかを、ツールチェーンの `share/doc/rust/COPYRIGHT-library.html` で確かめる。

## ロードマップ（要約）

詳細は GitHub のマイルストーンを参照。

- **M0 基盤整備**: モノレポ、ライセンス、CI、ADR（ブラウザ完結・描画ライブラリ・ChartSpec の形式）。完了条件は、CI が通り `pnpm dev` で WASM を呼ぶ画面が開くこと。
- **M1 MVP**: CSV / TSV / JSON の読み込み、区切り文字・文字コード（UTF-8 / Shift_JIS）・ヘッダーの自動判定、型推定、基本 6 種（テーブル・棒・折れ線・散布図・円・ヒートマップ）のギャラリー、PNG 書き出し。10 万行でもフリーズしない。
- **M2 判定エンジンと網羅**: 宣言的な成立条件、候補の列挙、グラフの種類の追加、自動集計、並び順、成立しなかったものの理由の一覧。
- **M3 書き出しと仕上げ**: PNG / SVG / HTML（オフラインで開ける同梱版）/ JSON、一括 zip、テーマ、簡易編集、ネストした JSON と NDJSON。
- **M4 公開とセルフホスト**: 静的ホスティングでの公開、CSP、Docker / 単一バイナリ / 静的ファイルのリリース、プライバシーポリシー。
- **M5 大規模データとサーバーワーカー（任意）**: CLI（`kaleidata analyze` の JSON と HTML、入力の上限）。サーバーワーカーは入れないことにした（ADR-0031）。

## やらないこと

- データを保存・送信する機能（アカウント、共有リンク、クラウド保存など）を、ADR なしで足さない。
- コアに描画ライブラリや UI の事情を持ち込まない。
- 成立条件を満たさないグラフを「とりあえず表示」しない。
