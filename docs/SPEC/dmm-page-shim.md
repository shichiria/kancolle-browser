# DMM ページへの注入（`game_init.js`）

最終照合: 2026-12-28 / v0.6.0

`src-tauri/src/game_init.js` を、ゲーム用 WebView `game-content` の初期化スクリプトとして注入する。WebView2 は全フレームで実行するため、先頭で最上位フレームかを調べ、違えば何もしない。

## 担当すること

- `navigator.userAgentData` を Edge の値にそろえる（[../KNOWLEDGE/dmm-connection.md](../KNOWLEDGE/dmm-connection.md)）。
- DMM のヘッダーなどを隠し、`#game_frame` をウィンドウに固定する。
- 最上段にコントロールバーを置く（[windows.md](windows.md) 6 節）。
- イベント海域の基地航空隊の補給警告を出す（[overlay.md](overlay.md) 7 節）。

## 守ること

- ゲームの iframe（別オリジン）の中を読まない・書き換えない。
- ゲームへの入力を作らない。操作の自動化をしない。
- 表示に使う状態は、アプリのコマンドの戻り値だけから取る。
- 艦名など外から来た文字列は `textContent` で入れる。
- DMM 側の構造が変わったときも、`#game_frame` を置くのに必要な最小限の変更に留める。

## 値の渡し方

`game_window/mod.rs` の `build_game_init_script` が、次の目印を置き換えてから注入する。大きさの定義は同ファイルの定数だけに置く。

| 目印 | 値 |
|---|---|
| `__KC_GAME_WIDTH__`・`__KC_GAME_HEIGHT__` | 1200・720 |
| `__KC_CONTROL_BAR_HEIGHT__` | 28 |
| `__KC_EDGE_MAJOR_VERSION__`・`__KC_EDGE_FULL_VERSION__` | インストール済み WebView2 の版 |
| `__KC_LAYOUT_DIAGNOSTICS__` | debug build だけ真。DMM ページの配置を診断ログへ送る |

DMM の代わりに確認用ページで動かす方法は `scripts/ui-check/README.md`。
