# 自分のサーバーや手元で動かす

kaleidata は、静的なファイルを配るだけで動きます。読み込んだデータはブラウザの中だけで処理し、サーバーには送りません。次の 3 つのどれでも、同じ画面になります。

| 方法 | 向いている場面 |
|---|---|
| [単一バイナリ](#単一バイナリ) | 自分の PC で使う。インストールなしで試す |
| [Docker](#docker) | コンテナを動かせるサーバーに置く |
| [静的ファイル](#静的ファイル) | nginx などの Web サーバーがすでにある |

## 単一バイナリ

1. [Releases](https://github.com/otajisan/kaleidata/releases) から、OS に合うファイルを落として展開する

   | OS | ファイル |
   |---|---|
   | macOS（Apple シリコン） | `kaleidata-aarch64-apple-darwin.tar.gz` |
   | macOS（Intel） | `kaleidata-x86_64-apple-darwin.tar.gz` |
   | Linux（x86_64） | `kaleidata-x86_64-unknown-linux-musl.tar.gz` |
   | Linux（ARM64） | `kaleidata-aarch64-unknown-linux-musl.tar.gz` |
   | Windows（x86_64） | `kaleidata-x86_64-pc-windows-msvc.zip` |

2. 起動して、表示された URL をブラウザで開く

   ```bash
   ./kaleidata serve
   ```

   Windows では、PowerShell で `.\kaleidata.exe serve` を実行する

既定では、起動した PC からだけ開けます（`127.0.0.1:8080`）。ほかの PC からも使うときは `--host 0.0.0.0`、ポートを変えるときは `--port 3000` のように指定します。

バイナリには OS のメーカーに登録した署名がないので、初回に警告が出ることがあります。[ファイルを確かめて](#ファイルを確かめる)から、次のようにして起動してください。

- macOS: `xattr -d com.apple.quarantine ./kaleidata` を実行する
- Windows: 警告の「詳細情報」から「実行」を選ぶ

### コマンドラインでグラフの定義を出す

同じバイナリで、ブラウザを開かずにファイルを処理できます。画面と同じ処理（文字コードと形式の判定、型推定、グラフの判定）を手元で行い、描けるグラフの定義を JSON で出します。データはどこにも送りません。

```bash
./kaleidata analyze sales.csv --pretty          # 標準出力に出す
./kaleidata analyze sales.csv -o charts.json    # ファイルに書く
cat events.ndjson | ./kaleidata analyze -       # 標準入力から読む
./kaleidata analyze sales.csv --format html -o charts.html   # グラフを HTML にまとめる
./kaleidata analyze big.csv --max-input-mb 512 -o charts.json  # 128 MB より大きいファイルを読む
```

出力の `analysis.specs` の 1 件ずつが、画面の「JSON で書き出す」と同じ形式のグラフの定義です。大きなデータはサンプリングしてから定義を作ります。サンプリングのシードは画面と同じなので、同じファイルからは画面と同じグラフになります。`--seed` で別の数を渡しても、同じ数なら同じ結果になります。

`--format html` を付けると、すべてのグラフを 1 つの HTML にまとめます。画面で何も選ばずに「まとめて保存」した HTML と同じもので、オフラインで開け、開いても外部と通信しません。色は `--theme light`（既定）、`--theme dark`、`--theme color-safe` から選べます。リリースのバイナリと Docker イメージでは、そのまま使えます。ソースからビルドするときは、先に `pnpm build` が必要です。

`-o` で書いたファイルには、列名や値が入ります。元のデータと同じように扱ってください（Linux と macOS では、自分だけが読める権限で作ります）。

読めないファイルのときは、エラーの種類（`invalid_json` など）だけを出して、終了コード 1 で終わります。ログに残っても困らないように、値・列名・ファイル名は出しません。

読み込む入力（ファイルと標準入力）は、既定で 128 MB（1 MB = 1,048,576 バイト）までです。超えた入力は、全体を読み込まずに終了コード 1 で止めます。`--max-input-mb` で上限を変えられます。処理中のメモリは、典型的なデータでファイルの約 5 倍、空のセルが多いデータで約 30 倍になるので、マシンのメモリに合わせて決めてください（[ADR-0030](adr/0030-cli-input-limit.md)）。手元で 128 MB 近いファイル（約 400 万行）を処理すると、10 秒ほどかかり、メモリを約 540 MB 使いました。画面（ブラウザ）で読めるファイルは 50 MB までのままです。

## Docker

```bash
docker run --rm -p 127.0.0.1:8080:8080 ghcr.io/otajisan/kaleidata
```

http://127.0.0.1:8080 で開けます。ほかの PC からも使うときは `-p 8080:8080` にします。版を固定するときは `ghcr.io/otajisan/kaleidata:0.1.0` のように書きます。

ファイルの書き込みも特別な権限も要らないので、`--read-only --cap-drop ALL` を付けても動きます。

## 静的ファイル

[Releases](https://github.com/otajisan/kaleidata/releases) の `kaleidata-web.tar.gz` を展開し、ドメインの直下（`/`）で配信します。

**HTTP ヘッダーを必ず付けてください。** データを処理する Web Worker の通信の制限（CSP）は、ページの中には書けず、ヘッダーでしか指定できません。付けなくても画面は動きますが、データを外に出さないための守りが 1 つ減ります。GitHub Pages のように、ヘッダーを設定できない公開先は勧めません。

必要なヘッダーは、同梱の `_headers` に書いてあります。Cloudflare と Netlify はこのファイルをそのまま読みます。ほかの Web サーバーでは、次のように設定します。

### nginx

```nginx
server {
    listen 8080;
    root /srv/kaleidata;
    charset utf-8;
    # 前段のプロキシやポートの変換があっても、正しい URL に転送する。
    absolute_redirect off;

    gzip on;
    gzip_types text/css text/javascript application/javascript application/json application/wasm text/plain;

    add_header Content-Security-Policy "connect-src 'self'; frame-ancestors 'none'" always;
    add_header Referrer-Policy "no-referrer" always;
    add_header X-Content-Type-Options "nosniff" always;

    # location の中で add_header を使うと、外側の add_header は効かなくなる。
    # そのため、必要なものをすべて書く。
    location /_app/immutable/ {
        add_header Content-Security-Policy "connect-src 'self'; frame-ancestors 'none'" always;
        add_header Referrer-Policy "no-referrer" always;
        add_header X-Content-Type-Options "nosniff" always;
        add_header Cache-Control "public, max-age=31536000, immutable" always;
    }

    location /_app/immutable/workers/ {
        add_header Content-Security-Policy "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; worker-src 'none'; base-uri 'none'" always;
        add_header Referrer-Policy "no-referrer" always;
        add_header X-Content-Type-Options "nosniff" always;
        add_header Cache-Control "public, max-age=31536000, immutable" always;
    }

    location = /_headers {
        return 404;
    }
}
```

### Caddy

```caddyfile
:8080 {
	root * /srv/kaleidata
	encode

	header Referrer-Policy "no-referrer"
	header X-Content-Type-Options "nosniff"
	header /_app/immutable/* Cache-Control "public, max-age=31536000, immutable"

	@worker path /_app/immutable/workers/*
	header @worker Content-Security-Policy "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; worker-src 'none'; base-uri 'none'"
	@page not path /_app/immutable/workers/*
	header @page Content-Security-Policy "connect-src 'self'; frame-ancestors 'none'"

	respond /_headers 404
	file_server
}
```

### 設定を確かめる

ブラウザの開発者ツールの「ネットワーク」で `core.worker-….js` を選び、レスポンスヘッダーの `Content-Security-Policy` が `default-src 'none'` で始まっていれば、正しく設定できています。

## インターネットに公開するとき

単一バイナリと Docker は、HTTPS・圧縮・接続数の制限を持ちません。nginx や Caddy などのリバースプロキシの後ろに置いてください。ヘッダーは kaleidata が付けるので、プロキシでは上書きせずに通します。

kaleidata はアクセスログを出しませんが、プロキシやホスティング先は記録することがあります。同梱のプライバシーポリシー（`/privacy/`）は、接続の情報の扱いを「サイトの運営者にお問い合わせください」と案内しています。公開する人は、問い合わせに答えられるようにしておいてください。

## ファイルを確かめる

[GitHub CLI](https://cli.github.com/) があれば、このリポジトリの GitHub Actions で作られたファイルであること（差し替えられていないこと）を確かめられます。

```bash
gh attestation verify kaleidata-aarch64-apple-darwin.tar.gz --repo otajisan/kaleidata
gh attestation verify oci://ghcr.io/otajisan/kaleidata:0.1.0 --repo otajisan/kaleidata
```

ダウンロードの途中で壊れていないかだけなら、Releases の `SHA256SUMS` でも確かめられます。同じ場所に置いてあるので、差し替えには気づけません。

```bash
sha256sum --check --ignore-missing SHA256SUMS      # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS  # macOS
```

同梱しているソフトウェアのライセンスは、画面の下の「ライセンス」か、`kaleidata licenses` で読めます。
