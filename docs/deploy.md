# 公式サイトの公開

公式サイトは Cloudflare Workers の静的アセット配信で公開する（[ADR-0024](adr/0024-hosting-and-headers.md)）。設定は `apps/web/wrangler.jsonc`、手順は `.github/workflows/deploy.yml` にある。自分のサーバーに置く人は、この手順を使わなくてよい。

## 最初の準備

1. Cloudflare のアカウントを作り、Workers の画面で `workers.dev` のサブドメインを決める。URL に出るので、本名などを含めない
2. API トークンを作る。権限はアカウントの「Workers Scripts: Edit」だけにし、対象のアカウントも 1 つに絞る
3. GitHub の Settings → Environments で `production` を作り、Deployment branches and tags を `main` ブランチと `v*` タグだけに絞る
4. Settings → Rules → Rulesets で `v*` タグのルールセットを作り、作成・更新・削除を自分だけに絞る。タグを push できる人は、公開用のトークンを使えるため
5. `production` に次の値を登録する

| 種類 | 名前 | 値 |
|---|---|---|
| Secret | `CLOUDFLARE_API_TOKEN` | 2 で作ったトークン |
| Secret | `CLOUDFLARE_ACCOUNT_ID` | アカウント ID |
| Variable | `SITE_URL` | `https://kaleidata.<サブドメイン>.workers.dev`（末尾の `/` は付けない） |

シークレットは、リポジトリ全体ではなく `production` にだけ登録する。リポジトリ全体に登録すると、ほかのワークフローからも読める。

Web Analytics など、ページにスクリプトを差し込む Cloudflare の機能は有効にしない。プライバシーポリシーの記述と合わなくなり、CSP にも止められる。

## 公開する

- `v*` タグを push すると公開される
- Actions の deploy ワークフローを `main` で手動実行しても公開できる
- どちらの場合も、`main` に入っていないコミットは公開できない

公開のあとに、公開した URL に対して e2e を流す。失敗したら、Cloudflare の画面（Deployments）で前の版に戻す。初めて公開した直後は、証明書の用意が間に合わずに失敗することがある。数分待ってから、失敗したジョブをやり直す。

## 手元で確かめる

```bash
pnpm build                  # 静的ファイルを作る
pnpm test:e2e:cloudflare    # Cloudflare のローカル実装に e2e を流す。アカウントは要らない
BASE_URL=https://… pnpm test:e2e   # 公開した URL に e2e を流す
```
