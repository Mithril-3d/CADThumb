# CADThumb — Native Windows 3D / CAD Thumbnail Provider

Windows 10 / 11 エクスプローラーで各種 3D・CAD・スライサーファイルのサムネイルを高速・高品質に表示する **完全ネイティブ x64 `IThumbnailProvider`** です。

.NET ランタイムや VC++ 再頒布可能パッケージに一切依存せず、単一のネイティブ DLL（約 1.2 MB）と多言語対応（6言語）のネイティブセットアップで動作します。

## 主な特徴

- **外部ランタイム不要（Rust ネイティブ）**: CRT 静的リンクにより .NET も VC++ ランタイムも不要。
- **6言語 i18n 対応**: 日本語 / English / 中文(简体) / 한국어 / Deutsch / Français（OS 言語から自動選択＋セットアップ画面でリアルタイム切替可能）。
- **Z-buffer + 2x2 SSAA ソフトウェアラスタライザー**: 三角形の間引きなし、穴あき・前後破綻・白線（シーム）ゼロ、3点照明＋両面シェーディング＋形式別 Up 軸自動対応。
- **STEP B-Rep ソリッド・テッセレーション**: AP242 メッシュだけでなく、一般 CAD 出力の `ADVANCED_FACE`（平面・穴あき平面・円柱・円錐・球・トーラス・B-Spline 曲面）とアセンブリ変換を直接ソリッド化。
- **安全・非管理者インストール**: PowerShell 不要・UAC 不要のユーザー単位登録（`HKCU`）。既存関連付けの自動バックアップ＆復元、ZIP ボム対策、XXE 防止、COM 境界パニック保護を実装。

## 対応フォーマット（全 22 拡張子）

| カテゴリ | 拡張子 | 処理方式 |
| :--- | :--- | :--- |
| **3Dプリント / メッシュ** | `.stl`, `.3mf`, `.obj`, `.ply`, `.amf`, `.off` | 直接 3D レンダリング（`.3mf` は埋め込みサムネイル優先） |
| **glTF / VRM** | `.glb`, `.gltf`, `.vrm` | glTF 2.0 ノード階層変換付き 3D レンダリング |
| **スライサー** | `.gcode`, `.gco`, `.bgcode` | 埋め込みサムネイル（PNG/JPEG/QOI）優先 / ツールパス 3D 描画 |
| **CAD (汎用)** | `.step`, `.stp`, `.dxf` | STEP B-Rep ソリッド / AP242 / DXF 3DFACE・図形描画 |
| **CAD / CG プロジェクト** | `.sc` (SolidCraft), `.fcstd` (FreeCAD), `.f3d` (Fusion 360), `.blend` (Blender) | 埋め込み高解像度サムネイル高速抽出 |
| **SOLIDWORKS** | `.sldprt`, `.sldasm`, `.slddrw` | OLE2 複合ファイル埋め込みプレビュー抽出（既存ハンドラ優先保持） |

## インストール・使い方

1. `dist\CADThumb-Setup.exe` を起動します（`CADThumb.dll` を同じフォルダに配置）。
2. 各拡張子の現在の担当アプリを確認し、CADThumb を使う形式・モデル色・背景を選んで「適用」をクリック（管理者権限不要・常駐なし）。
3. CLI 検証: `.\dist\CADThumb-Setup.exe --render <ファイル> out.png 256 #E07A38 dark`

## ビルド

```powershell
.\build.ps1
cargo test --release
```

## License

[MIT](LICENSE)
