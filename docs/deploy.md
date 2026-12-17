# 公式サイトの公開とリリース

公式サイトは Cloudflare Workers の静的アセット配信で公開する（[ADR-0024](adr/0024-hosting-and-headers.md)）。設定は `apps/web/wrangler.jsonc`、手順は `.github/workflows/deploy.yml` にある。自分のサーバーに置く人は、代わりに[セルフホストの手順](self-hosting.md)を見る。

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

## リリースする

1. 版を上げる PR を出す。`Cargo.toml` の `version`、`apps/web/package.json` の `version`、`Cargo.lock` をそろえ、`docs/self-hosting.md` の例の版も直す
2. マージしたら、Actions の release ワークフローを `main` で手動実行し、すべての OS でビルドできることを確かめる（何も公開しない）
3. `main` のコミットに `v<版>` のタグを付けて push する。公式サイトの公開、GitHub Release の下書き、GHCR への push が動く
4. 下書きの添付ファイルを落とし、[チェックサムと来歴証明](self-hosting.md#ファイルを確かめる)を確かめてから公開する
5. 初めてのリリースでは、GHCR のパッケージが公開になっているかを確かめる。非公開なら、パッケージの設定で公開に変える

タグを push すると、イメージは下書きの確認を待たずに GHCR に入る。問題が見つかったら、タグを付け直さずに次の版を出す。
