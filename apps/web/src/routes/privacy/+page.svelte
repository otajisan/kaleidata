<script lang="ts">
	import { resolve } from '$app/paths';
	import { APP_NAME } from '#lib';
	import AppHeader from '../../lib/components/AppHeader.svelte';
</script>

<svelte:head>
	<title>プライバシーポリシー - {APP_NAME}</title>
</svelte:head>

<AppHeader />

<main>
	<h1>プライバシーポリシー</h1>
	<p class="updated">最終更新日: 2026 年 12 月 17 日</p>

	<h2>読み込んだデータ</h2>
	<p>
		{APP_NAME} は、読み込んだファイルをお使いのブラウザの中だけで処理します。ファイルの中身、ファイル名、列名、集計した値を、サーバーや第三者に送ることはありません。
	</p>
	<p>
		データはブラウザのメモリにだけ置きます。ページを閉じるか読み込み直すと消えます。グラフを書き出したときは、お使いの端末にファイルとして保存されます。
	</p>

	<h2>Cookie とアクセス解析</h2>
	<p>
		{APP_NAME} は、Cookie、アクセス解析、広告を使いません。外部のサイトからフォントやスクリプトを読み込むこともありません。
	</p>

	<h2>アクセスの記録</h2>
	<p>
		ページを表示するとき、ブラウザは配信元のサーバーに接続します。このとき、IP
		アドレス、ブラウザの種類、アクセスした日時と URL などの情報が配信元に伝わります。
	</p>
	<ul>
		<li>
			<strong>公式サイト</strong>: 配信に Cloudflare を使っています。接続の情報は、Cloudflare
			が配信と不正アクセスの防止のために扱います。扱い方は
			<a href="https://www.cloudflare.com/privacypolicy/" rel="noreferrer">
				Cloudflare のプライバシーポリシー
			</a>をご覧ください。開発者は、アクセスごとの記録を保存しません。アクセス数などの集計は見ることがあります。
		</li>
		<li>
			<strong>ほかの人が立てたサイト</strong>: {APP_NAME}
			は誰でも自分のサーバーに置けます。その場合の接続の情報の扱いは、サイトの運営者にお問い合わせください。
		</li>
	</ul>

	<h2>変更とお問い合わせ</h2>
	<p>
		内容を変えたときは、このページを更新します。変更の履歴とソースコードは
		<a href="https://github.com/otajisan/kaleidata" rel="noreferrer">GitHub</a>
		で公開しています。お問い合わせは
		<a href="https://github.com/otajisan/kaleidata/issues" rel="noreferrer">GitHub の Issue</a>
		にお寄せください。Issue は誰でも読めるので、個人情報や業務データは書かないでください。
	</p>

	<p><a href={resolve('/')}>{APP_NAME} を開く</a></p>
</main>

<style>
	main {
		max-width: 44rem;
		margin: 0 auto;
		padding: 3rem clamp(1rem, 4vw, 2.5rem) 4rem;
		line-height: 1.9;
	}

	h1 {
		margin: 0 0 0.25rem;
		font-size: 2rem;
		font-weight: 800;
	}

	.updated {
		margin-top: 0;
		color: var(--muted);
		font-size: 0.875rem;
	}

	h2 {
		margin: 2.5rem 0 0.5rem;
		font-size: 1.125rem;
	}

	li {
		margin-bottom: 0.5rem;
	}
</style>
