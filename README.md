# KanColle Browser(SP1)

艦隊これくしょん（艦これ）用のクロスプラットフォーム専用ブラウザです。リアルタイムの艦隊管理、戦闘分析、遠征管理などの機能を備えています。

[Tauri v2](https://tauri.app/) + React + TypeScript で構築。

> **Note:** HTTPS通信の傍受によるAPI取得のため、初回起動時にCA証明書のインストールが必要です。macOSではキーチェーンへの登録確認、WindowsではUACダイアログが表示されます。


## 機能

- **艦隊ダッシュボード** — 全4艦隊のリアルタイム表示（HP・燃料・弾薬・士気）、司令部施設表示
- **遠征チェッカー** — 成功/大成功の判定とカウントダウンタイマー。残り時間はゲーム上部のバーに常に表示
- **出撃任務チェッカー** — 314以上の任務に対応した編成条件の自動判定
- **海域ルート推奨編成** — 通常海域（1-1〜7-5）のルート制御用推奨編成チェッカー
- **戦闘ログ** — HP/ダメージ・陣形・制空値の記録とマップルート可視化
- **コントロールバー** — ゲーム上部の1行から、すべての画面を1クリックで開閉。窓の位置と大きさは次の起動でも同じ
- **ミニマップ** — マップルートをゲーム画面に重ねて表示（ボス表記対応）。バーから1クリックで表示/非表示、ドラッグで移動
- **大破の予告** — 進撃・撤退を選ぶ前に、大破した艦の名前を表示
- **装備改修トラッカー** — 曜日別の改修可否カレンダーと改修履歴、消費装備表示
- **艦娘・装備一覧** — フィルタ付きの艦娘リストと装備リスト
- **Google Drive 同期** — 任務進捗・改修履歴・戦闘ログ・戦果データのクラウドバックアップ（任意）
- **クロスプラットフォーム** — macOS（WKWebView）/ Windows（WebView2）。どちらもローカルMITMプロキシで艦これAPIを取得

## 基本方針（特徴）
- デフォルトで使いやすくする
- UIは凝らない
- 普段の艦これを便利にする

## インストール方法
[https://github.com/shichiria/kancolle-browser/releases](https://github.com/shichiria/kancolle-browser/releases)に遷移する。

- **Mac**: `KanColle.Browser_[バージョン]_universal.dmg`
- **Windows**: `KanColle.Browser_[バージョン]_x64_en-US.msi`

上記ファイルをダウンロードしてインストールしてください。macOS版は下記の「macOS でのインストール」も参照してください。

## macOS でのインストール

本アプリはコード署名されていないため、ダウンロード後にそのままダブルクリックすると「開発元を確認できないため開けません」と表示されます。

以下の手順で開いてください:

1. アプリインストール後にダブルクリック
2. KanColle Browserは開いていません・・・のダイアログを出し、完了を押す
3. 設定からプライバシーとセキュリティを開く
4. 一番下にスクロールして、お使いのMacを保護するために・・・でこのまま開くを押す
5. さらにダイアログが出てくるのでこのまま開くを押す

この操作は初回のみ必要です。2回目以降は通常通りダブルクリックで起動できます。

## 注意点
まだベータ版なのでデータ構造が変わって前のバージョンのログが読み込めなくなる可能性があります。

開発後にまだイベントがないため、イベント海域では使用しないでください。
連合艦隊など動作がおかしくなる可能性があります。


## 証明書のアンインストール方法

特に残しておいても実害はないので気になる方だけアンインストールしてください。

### Windows
  1. Win + R → certmgr.msc を開く
  2. 信頼されたルート証明機関 → 証明書 を展開
  3. 「KanColle Browser CA」を探して右クリック → 削除

### macOS
  1. Keychain Access.app を開く
  2. 証明書 を選択
  3. 「KanColle Browser CA」を探して右クリック → 削除


## 必要環境

- [Rust](https://www.rust-lang.org/tools/install) 1.70+
- [Node.js](https://nodejs.org/) 18+
- プラットフォーム固有:
  - **macOS**: Xcode Command Line Tools
  - **Windows**: [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)（C++ ワークロード）、WebView2 ランタイム

## ビルド・起動

```bash
# フロントエンドの依存関係をインストール
npm install

# 開発モードで起動
npm run tauri dev

# プロダクションビルド
npm run tauri build
```

Google Drive同期を含むビルドでは、OAuthデスクトップクライアントの値を
`KANCOLLE_GOOGLE_CLIENT_ID` と `KANCOLLE_GOOGLE_CLIENT_SECRET` の環境変数で
ビルド時に指定してください。値を変更した場合はアプリを再ビルドし、漏えい時は
Google Cloud Consoleでクライアントをローテーションしてください。

## 診断ログ

不具合を後から再現・修正できるよう、起動のたびに次のログを自動保存します。

- `local/logs/session_YYYYMMDD_HHMMSS_mmm_PID.log` — Rust、WebView console、未処理例外、起動・終了、プロキシの起動単位ログ
- `local/action_logs/actions_YYYYMMDD.jsonl` — API、画面遷移、クリック、コマンドの時系列ログ（各行にセッションIDを付与）
- `sync/raw_api/*.json` — 設定で明示的に有効化した場合の艦これAPIリクエスト/レスポンス（起動時はOFF）
- `sync/battle_logs/*.json` — 出撃・戦闘の構造化ログ

基準ディレクトリは Windows では `%LOCALAPPDATA%\com.eo.kancolle-browser`、macOS では `~/Library/Application Support/com.eo.kancolle-browser` です。診断ログと操作ログは90日（診断ログは最大200起動）保持します。`api_token`、OAuthトークン、Cookie等の認証値は保存前にマスクします。

## アーキテクチャ

```
src/                    # React フロントエンド
  App.tsx               # タブ切替・イベントリスナー
  App.css               # ルートレイアウト
  constants.ts          # ストレージキー定数
  diagnostics.ts        # console・未処理例外の永続ログ転送
  hooks/                # 管理タブ・UI倍率の共有
  components/
    homeport/           # 艦隊パネル・遠征/任務チェッカー
    battle/             # 戦闘ログ・マップルート・ノード詳細
    ships/              # 艦娘一覧（ソート・フィルタ）
    equips/             # 装備一覧
    improvement/        # 装備改修トラッカー
    settings/           # 設定・Drive同期・キャッシュ
    common/             # 共通UI（HpBar, DateRangePicker, ListTable等）

src-tauri/src/          # Rust バックエンド
  lib.rs                # Tauri セットアップ・プロキシ起動
  diagnostics.rs        # 起動単位ログ・ローテーション・秘密値マスク
  commands.rs           # Tauri コマンド（データ取得・キャッシュ・同期）
  game_window/          # ゲームウィンドウ（生成・ズーム・ミュート・撮影）
  control_bar.rs        # ゲーム上部のバーに出す状態
  window_toggle.rs      # バーからの画面の開閉
  window_layout.rs      # 窓の位置・大きさの保存と復元
  overlay.rs            # 重ね表示の配置と切り替え
  minimap_window.rs     # ミニマップの位置と大きさ
  cookie.rs             # Cookie 保存・読込
  ca.rs                 # CA証明書インストール
  migration.rs          # データディレクトリ移行
  api/                  # API傍受・ゲーム状態管理
  proxy/                # MITMプロキシ（hudsucker）
  battle_log/           # 戦闘データの記録・解析・保存
  quest_progress/       # 任務進捗の追跡
  sortie_quest/         # 出撃・演習任務の条件チェッカー
  expedition/           # 遠征条件の判定
  senka/                # 戦果計算・追跡
  improvement/          # 装備改修の追跡
  drive_sync/           # Google Drive 同期

src-tauri/data/         # 静的ゲームデータ
  expeditions.json      # 遠征定義（58以上）
  sortie_quests.json    # 任務条件（314以上）
  equipment_upgrades.json  # 装備改修カレンダー（366以上）
  map_recommendations.json # 通常海域の推奨編成
```

### API 傍受方式

- **macOS**: WKWebView の `proxy_url` に [ideamans-hudsucker](https://github.com/ideamans/hudsucker) のローカルMITMプロキシを指定
- **Windows**: WebView2 の起動引数にローカルMITMプロキシを指定。DMM系ドメインは直接接続し、`kancolle-server.com` の通信を傍受

プロキシは通常 `127.0.0.1:19080` を使用し、競合時はOSが割り当てた空きポートへフォールバックします。


## 免責事項

本ツールはゲームデータの閲覧・分析のみを行います。ゲーム操作の自動化は**一切行いません**。

「艦隊これくしょん」は株式会社KADOKAWAおよび合同会社DMM.comの登録商標です。本プロジェクトはいずれの企業とも提携・推奨の関係にありません。

## ライセンス

[MIT](LICENSE)
