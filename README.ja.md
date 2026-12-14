<p align="center">
  <img src="assets/CADThumb.png" width="96" height="96" alt="CADThumb アイコン" />
</p>

<h1 align="center">CADThumb</h1>

<p align="center">
  <strong>.NET 不要・Rust 製の高速 3D / CAD サムネイル拡張（Windows / macOS / Linux 対応）</strong><br/>
  常駐なし · 拡張子ごとの色設定・担当アプリ切替に対応
</p>

<p align="center">
  <a href="https://github.com/Mithril-3d/CADThumb/releases"><img src="https://img.shields.io/github/v/release/Mithril-3d/CADThumb?style=flat-square&logo=github&label=release&color=0067c0" alt="Release" /></a>
  <a href="https://github.com/Mithril-3d/CADThumb/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/Mithril-3d/CADThumb/release.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=build" alt="Build Status" /></a>
  <a href="https://github.com/Mithril-3d/CADThumb/releases"><img src="https://img.shields.io/github/downloads/Mithril-3d/CADThumb/total?style=flat-square&label=downloads&color=2ea880&cacheSeconds=3600" alt="Downloads" /></a><br/>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-555555?style=flat-square" alt="Platform" />
  <img src="https://img.shields.io/badge/formats-22%203D%2FCAD-3a94cc?style=flat-square" alt="22 Formats" />
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Mithril-3d/CADThumb?style=flat-square&label=license&color=333333&cacheSeconds=86400" alt="License" /></a>
</p>

<p align="center">
  <a href="README.md">English</a> | 日本語 · <a href="CHANGELOG.md">更新履歴</a>
</p>

<p align="center">
  <img src="assets/screenshot-ui.png" width="760" alt="CADThumb 設定・セットアップ画面" />
</p>

---

## 主な特徴

- **外部ランタイム完全不要**: 純 Rust＋CRT 静的リンクでビルドしているため、.NET ランタイムも VC++ 再頒布可能パッケージも OpenGL/DirectX 設定も不要です。
- **常駐なし・タスクトレイ不要**: Windows 公式のシェル拡張（`IThumbnailProvider`）として動作します。普段の CPU・メモリ消費はゼロで、フォルダを開いた瞬間だけ Windows の隔離プロセス（`dllhost.exe`）が一時的に `CADThumb.dll` を呼び出してサムネイルを生成します。
- **Z-buffer + 2×2 SSAA ソフトウェアラスタライザー**: 高密度 STL の三角形を間引かず全描画するため、穴あき・半透明化・前後破綻・白線（シーム）が起きません。
- **STEP（B-Rep）ソリッド描画**: AP242 メッシュだけでなく、一般 CAD 出力の `ADVANCED_FACE`（穴あき平面・円柱・円錐・球・トーラス・B-Spline 曲面）とアセンブリ変換を直接ソリッド化します。
- **Windows / macOS / Linux 共通のモダン設定 GUI**: 拡張子ごとの ON/OFF 切替、ライブ 3D プレビュー、モデル色ピッカー、背景スタイル 5 種（グラデーション / 白 / ダーク / 透過 / カスタム）を全 OS 共通の UI で操作できます（Windows / Linux では現在の担当アプリも一覧表示）。
- **上書きアップデート対応＆元に戻せるインストール**: 新しいバージョンをそのまま上書き導入しても色・背景設定や元の担当アプリのバックアップは壊れません。チェック OFF やアンインストール時に元の状態へ綺麗に復元します。
- **6 言語対応 UI**: 日本語 / English / 中文(简体) / 한국어 / Deutsch / Français（OS 言語自動判定＋画面内でリアルタイム切替）。

---

## 対応フォーマット（全 22 拡張子）

| カテゴリ | 拡張子 | サムネイル処理方式 |
| :--- | :--- | :--- |
| **3D プリント / メッシュ** | `.stl`, `.obj`, `.ply`, `.amf`, `.off` | 3D ソリッド直接レンダリング |
| **3MF / スライサー** | `.3mf`, `.gcode`, `.gco`, `.bgcode` | 内蔵画像（PNG / JPEG / QOI）を優先表示、未埋込時は 3D 生成 |
| **glTF / VRM** | `.glb`, `.gltf`, `.vrm` | glTF 2.0 3D 直接レンダリング（ノード階層変換対応） |
| **CAD** | `.step`, `.stp`, `.dxf` | STEP AP242 / B-Rep ソリッド化、DXF 3DFACE・図形描画 |
| **CAD / CG プロジェクト** | `.sc` (SolidCraft), `.fcstd` (FreeCAD), `.f3d` (Fusion 360), `.blend` (Blender) | 内蔵プレビュー画像を高速抽出 |
| **SOLIDWORKS** | `.sldprt`, `.sldasm`, `.slddrw` | OLE2 複合ファイルから内蔵プレビュー抽出 |

---

## インストールと仕組み

### Windows
1. [Releases](https://github.com/Mithril-3d/CADThumb/releases) から **`CADThumb-Setup.exe`**（単体完結インストーラー・約 3.4 MB）または **`CADThumb-Windows-x64.zip`** をダウンロードします。
2. `CADThumb-Setup.exe` を起動し、有効にしたい拡張子・モデル色・背景を選んで **「適用 (インストール)」** をクリックします。
   - 初回インストールおよび DLL 更新時のみ、Windows 11 24H2 等でも確実に動作させるため UAC 昇格で `%ProgramFiles%\CADThumb` と `HKLM` に DLL を登録します。
   - 管理者権限がない環境や UAC をキャンセルした場合は、`%LOCALAPPDATA%\CADThumb` と `HKCU` へのユーザー単位登録に自動フォールバックします。
   - **2 回目以降の色・背景・拡張子設定の変更には管理者権限（UAC）は不要**です。

### Linux（GNOME Files / Thunar / Nemo / Caja）
- **Debian / Ubuntu (`.deb`)**:
  ```bash
  sudo apt install ./cadthumb_*_amd64.deb
  ```
- **その他ディストリビューション（`.tar.gz`・root 不要）**:
  ```bash
  tar -xzf CADThumb-Linux-x64.tar.gz
  cd CADThumb-Linux-x64
  ./install.sh
  ```
  インストール後はアプリメニューの **CADThumb**（または `cadthumb-setup`）から、Windows 版と同じモダン設定 GUI で拡張子・モデル色・背景をカスタマイズできます。アンインストールは `./uninstall.sh`。

### macOS（Finder Quick Look、macOS 12+ Universal arm64 / x86_64）
1. [Releases](https://github.com/Mithril-3d/CADThumb/releases) から **`CADThumb-macOS-universal.zip`** をダウンロードして展開し、**`CADThumb.app`** を「アプリケーション」フォルダへ入れます（展開フォルダ内に `README_macOS.txt` も同梱しています）。
2. `CADThumb.app` をダブルクリックします。初回のみ未公証の警告が出た場合も**ターミナル不要**で開けます：警告を閉じる → **システム設定 → プライバシーとセキュリティ** を下にスクロール → **「このまま開く」** をクリック。
3. 設定画面が開いたら拡張子・色・背景を選んで **「適用」** をクリックします。Finder に表示されない場合は **システム設定 → 一般 → ログイン項目と機能拡張 → クイックルック** で **CADThumb Quick Look** を ON にしてください。
   ※ macOS の仕様上、`.stl` など Apple 純正の Quick Look が標準対応している一部形式は OS 標準プレビューが優先されます（`.step` / `.3mf` / `.gcode` / `.sc` 等は CADThumb で表示されます）。

### 内部で何をしている？ダウンロードした EXE は消していい？（Windows）
- 初回インストールまたは `CADThumb.dll` の更新時のみ UAC 昇格（`--register-machine`）を行い、DLL を **`%ProgramFiles%\CADThumb\`** に配置して `HKLM\SOFTWARE\Classes\CLSID` および `Shell Extensions\Approved` へ登録します（競合防止のため `HKCU` 側の CLSID キーは自動削除します）。
- 管理者権限がない場合や UAC をキャンセルした場合は、自動的に `%LOCALAPPDATA%\CADThumb\`＋`HKCU` へのユーザー単位登録へフォールバックします。
- すでに同一内容の DLL が配置済みであれば再書き込みをスキップするため、**2 回目以降の色変更・背景変更・拡張子トグルでは UAC は出ません**。
- **適用後、デスクトップやダウンロードフォルダにあった元の `CADThumb-Setup.exe` は削除しても問題ありません。** サムネイル表示はそのまま動き続けます。
- 後から色や拡張子を変更したい場合は、`%LOCALAPPDATA%\CADThumb\CADThumb-Setup.exe` を開いて再設定できます。

### アップデート・アンインストール方法
- **アップデート**: Windows / macOS / Linux いずれも古い版を消さずにそのまま新しい版を上書き導入できます。色・背景設定や元の担当アプリのバックアップはそのまま引き継がれます。
- **Windows アンインストール**: **Windows の「設定 → アプリ → インストールされているアプリ → CADThumb → アンインストール」**（または設定画面の「アンインストール」ボタン）を実行します。`HKLM` 登録がある場合は一度 UAC 昇格（`--unregister-machine`）で `HKLM` エントリと `%ProgramFiles%\CADThumb` を削除した上で、`HKCU` 側の設定を削除し**以前の担当アプリ（F3D や Bambu Studio 等）を自動復元**します。
- **macOS アンインストール**: 設定画面で「アンインストール」を押して設定を削除し、`/Applications/CADThumb.app` をゴミ箱へ入れれば Quick Look 拡張ごと完全に削除されます。
- **Linux アンインストール**: `.deb` は `sudo apt remove cadthumb`、`.tar.gz` は `./uninstall.sh` で配置ファイルをすべて削除します。

---

## CLI オプション

```powershell
# 未設定の推奨拡張子のみサイレントインストール
.\CADThumb-Setup.exe --install

# アンインストール（元の担当アプリへ復元）
.\CADThumb-Setup.exe --uninstall

# 任意の 3D ファイルを PNG として直接書き出し（検証用）
# 構文: --render <入力ファイル> <出力.png> [サイズ] [#RRGGBB] [light|white|dark|transparent|#RRGGBB]
.\CADThumb-Setup.exe --render model.step preview.png 256 #2EA880 transparent
```

---

## ソースからのビルド

要件: Windows x64 + Rust (`x86_64-pc-windows-msvc`)

```powershell
.\build.ps1
cargo test --release
```

ビルド成果物は `dist\CADThumb-Setup.exe` と `dist\CADThumb-Windows-x64.zip` に出力されます。

---

## ライセンス

[GNU General Public License v3.0 (GPL-3.0)](LICENSE)
