# 画面の検査（DMM につながない）

実際のアプリを、DMM とゲームサーバーにつながない状態で動かし、画面を検査・撮影する。ゲームへの操作は送らない。Windows 専用。

## 仕組み

- `server.mjs`: DMM ページの代わり（`http://127.0.0.1:19590/`）。中央に、記録済みのゲーム画面を 1 枚の画像として出す。
- `start.sh`: 識別子 `com.eo.kancolle-browser.uitest` の debug build を起動する。設定・記録・ブラウザのデータは `%LOCALAPPDATA%\com.eo.kancolle-browser.uitest` に分かれ、普段のデータには触れない。
- `lib.mjs`: WebView への接続（DevTools）と、記録済みの API 応答の再生。再生はアプリのプロキシ（19080）を通す。
- `windows.py`: 窓の一覧・移動・撮影。撮るのはアプリの窓だけで、画面のほかの部分は写らない（Pillow が必要）。

確認用ページを開くのは debug build だけで、開けるのは `127.0.0.1` に限る（`game_window::game_url`）。このときは HTTPS を復号しないので、CA 証明書の確認も飛ばす。

## 前提

- 普段のアプリを閉じておく。同じ名前の `kancolle-browser.exe` が 2 つあると `windows.py` は止まる。記録の再生は、検査版が実際に使っているプロキシのポートにだけ送る。
- 記録済みの API 応答（`sync/raw_api`）と画面（`local/action_logs/screenshots/known`）が普段のデータフォルダーにある。使う記録の番号と日時は `checks/common.mjs` と各検査に書いてある。別の記録を使うときは差し替える。

## 使い方

```sh
node scripts/ui-check/server.mjs &
sh scripts/ui-check/start.sh          # 初回はビルドに数分
node scripts/ui-check/checks/views.mjs
```

配布版と同じ、固めた画面で検査するときは、`start.sh` の代わりに次のとおり起動する。

```sh
npm run tauri build -- --debug --no-bundle --config '{"identifier":"com.eo.kancolle-browser.uitest"}'
sh scripts/ui-check/start.sh --built
```

| 検査 | 内容 |
|---|---|
| `checks/views.mjs` | 画面の開閉、点灯、隠れた窓・最小化した窓 |
| `checks/sortie.mjs` | 出撃から帰投まで: ミニマップ、戦闘情報、大破の予告と警告、陣形の枠、リロード |
| `checks/bar.mjs` | 知らせ、重ね表示の切り替え、ミニマップの調整、倍率 50〜200%、UI サイズ |
| `checks/restart.mjs before` → 起動し直す → `checks/restart.mjs after` | 窓の位置・大きさ・開閉・タブの復元 |
| `checks/latency.mjs` | 画面の開閉にかかる時間（約 25 秒） |
| `checks/gallery.mjs` | 全画面の撮影。検査はしない |

写真は `.offline-client/ui-check/` に出る（Git の対象外。`UI_CHECK_OUT` で変更できる）。検査は同じ窓を動かすので、1 本ずつ実行する。

終わったら `python scripts/ui-check/windows.py close KanColle` でアプリを閉じ、`server.mjs` を止める。
