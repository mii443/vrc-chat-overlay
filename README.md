# VRC Chat Overlay

Rust、[GPUI](https://www.gpui.rs/)、[`vrchat_osc`](https://github.com/minetake01/vrchat_osc) で作られた、Windows向けのVRChatチャット入力オーバーレイです。

## 機能

- どのアプリを操作中でも `Alt + N` で入力欄の表示・非表示を切り替え
- 起動中はWindowsの通知領域に常駐アイコンを表示
- 通知領域アイコンの右クリックメニューからアプリを終了
- 通知領域からクリップボードのUnicode列・CF_HTML生データを確認
- CF_UNICODETEXTをエスケープ表記で編集し、`\r`・`\n`・`\t`・`\0`・`\u{XXXX}`などを直接挿入
- マウスのあるディスプレイ中央に表示し、自動で入力欄へフォーカス
- `Enter` でVRChatのチャットボックスへ即時送信
- `Esc` で入力内容を消して非表示（`Alt + N` で閉じた場合は入力内容を保持）
- 日本語IME入力に対応
- VRChatの上限に合わせて144文字まで入力可能
- 送信後は自動でウィンドウを非表示

## 使い方

1. VRChatのAction Menuから `Options` → `OSC` を有効にします。
2. アプリを起動します。
3. `Alt + N` を押してメッセージを入力します。
4. `Enter` を押して送信します。

OSCはVRChatの標準受信先 `127.0.0.1:9000` に送信します。

## ソース構成

- `src/main.rs` — エントリーポイント
- `src/app.rs` — GPUIの起動、テーマ、グローバルホットキー
- `src/hotkey.rs` — Altを保持した再押下にも対応するWindowsキーフック
- `src/clipboard_viewer.rs` — クリップボード形式・Unicode・生バイトの診断ビューアー
- `src/overlay.rs` — 入力UI、表示状態、送信操作
- `src/osc.rs` — VRChat OSCクライアントと送信処理
- `src/platform.rs` — ウィンドウ表示・配置などのWindows連携
- `src/tray.rs` — 通知領域アイコンの作成・保持
- `src/config.rs` — OSCアドレス、文字数、ウィンドウサイズなどの定数

## 開発・ビルド

最新の安定版Rustを用意して、次を実行します。

```powershell
cargo run
```

リリースビルドは次のコマンドです。

```powershell
cargo build --release
```

クリップボードビューアーを直接開いて起動する場合：

```powershell
vrc-chat-overlay.exe --clipboard-viewer
```

ビューアー上部の編集欄では、通常の文字に加えて `\r` などのエスケープ表記を使用できます。「クリップボードへ書き込み」を押すと実際の制御文字へ変換し、WindowsのCF_UNICODETEXTとして保存します。この操作ではCF_HTMLなど、CF_UNICODETEXT以外の既存形式は削除されます。

生成物は `target\release\vrc-chat-overlay.exe` です。リリースビルドではコンソールウィンドウを表示しません。

`Alt + N` がほかのアプリに登録済みの場合は起動時にエラーになります。そのアプリ側のショートカットを変更してから再起動してください。
