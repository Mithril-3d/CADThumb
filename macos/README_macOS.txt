============================================================
CADThumb for macOS - はじめにお読みください / Getting Started
============================================================

[日本語]
1. 「CADThumb.app」を「アプリケーション」フォルダへドラッグしてください。
2. 「CADThumb.app」をダブルクリックして起動します。
3. 初回のみ、macOS の警告（「開発元を確認できないため開けません」など）が
   出た場合は、ターミナルを使わずに以下の操作で開けます：
   (a) 警告ダイアログを閉じる（「完了」または「キャンセル」）
   (b) 「システム設定」→「プライバシーとセキュリティ」を開く
   (c) 下へスクロールし、「"CADThumb.app" はブロックされました」の横にある
       「このまま開く」をクリックして許可する
4. 設定画面が開いたら、有効にする拡張子・色・背景を選んで「適用」を押します。
   Finder でサムネイルが出ない場合は、
   「システム設定」→「一般」→「ログイン項目と機能拡張」→「クイックルック」で
   「CADThumb Quick Look」を ON にしてください。
   ※ macOS の仕様上、.stl など Apple 標準の Quick Look が対応している一部形式は
     OS 標準プレビュー（白モデル）が優先されます。.step / .3mf / .gcode / .sc などは
     CADThumb で表示されます。

------------------------------------------------------------

[English]
1. Drag "CADThumb.app" into your Applications folder.
2. Double-click "CADThumb.app" to launch it.
3. On first launch, if macOS shows a warning because this open-source build
   is ad-hoc signed (no terminal needed):
   (a) Close the warning dialog ("Done" or "Cancel").
   (b) Open System Settings -> Privacy & Security.
   (c) Scroll down and click "Open Anyway" next to "CADThumb.app was blocked".
4. Choose your extensions, model colors, and background style, then click Apply.
   If thumbnails do not appear in Finder, enable "CADThumb Quick Look" under
   System Settings -> General -> Login Items & Extensions -> Quick Look.
   Note: Due to macOS Quick Look priority rules, built-in Apple previews (such as
   .stl) take precedence over third-party extensions; formats like .step, .3mf,
   .gcode, and .sc are rendered by CADThumb.
