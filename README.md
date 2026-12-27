# Avatar Changer

VRChat のアバター一覧を取得し、検索・タグ管理・OSC または API による切り替えを行う Windows デスクトップアプリです。

## ダウンロード

[Avatar Changer 配布ページ](https://gifumaster.github.io/vrc_avatar_changer3/) から Windows 版の最新版をダウンロードできます。画面例やセットアップ手順も掲載しています。

過去のバージョンは [GitHub Releases](https://github.com/gifumaster/vrc_avatar_changer3/releases) から取得できます。

配布物は通常次のどちらかです。

- `Avatar Changer_x.y.z_x64-setup.exe`
- `Avatar Changer_x.y.z_x64_en-US.msi`

通常は `setup.exe` を使えば問題ありません。

## できること

- VRChat ログイン
- 2FA 対応
- アバター一覧取得
- サムネイル付き表示
- 検索
- ローカルタグの追加・編集
- VRChat のアバタータグの取得・表示（読み取り専用）
- タグ取得元（すべて / VRChat / Local）・複数タグ・タグ未設定による絞り込み
- ランダムでアバター詳細を開く
- OSC または API によるアバター切り替え
- 切り替え方法の選択と OSC Host / Port 設定

## 使い方

1. アプリを起動します。
2. 必要なら `Settings` から設定パネルを開きます。
3. VRChat にログインします。
4. `Refresh latest 20` または `Fetch all` でアバター一覧を取得します（最新取得件数は設定で変更できます）。
5. 検索欄やタグで絞り込みます。
6. カードをクリックして詳細を開き、`Switch` で設定した方式に応じて切り替えを実行します。

### タグ管理・絞り込み（v0.1.24 以降）

一覧の `Tags` を開き、タグの取得元を選択します。

- `すべて`：ローカルタグと VRChat タグの両方を対象にします。
- `VRChat`：VRChat から取得したアバタータグのみを対象にします。
- `Local`：アプリで追加・編集したローカルタグのみを対象にします。

複数タグを選択した場合、`All` はすべての選択タグを含むアバター、`Any` はいずれかのタグを含むアバターを表示します。`未設定` は選択した取得元にタグがないアバターを表示します。

VRChat タグは一覧取得時に同期され、アバター詳細で確認できます。読み取り専用のため、アプリ内で編集できるのはローカルタグのみです。取得元が `VRChat` または `すべて` の場合、既存キャッシュで VRChat タグが未取得のアバターは、タグがないと確定できないため `未設定` に含まれません。`Fetch all` で取得できます。

## 補足

- ID/PASSは保存しません。
- API認証情報は Windows Credential Manager に保存されるため漏洩することはありません。
- アバター一覧とサムネイルはローカルにキャッシュされます。
- アバター一覧の取得は UI から明示的に実行したときだけ行われます。
- サムネイル URL は期限切れになるため、取得済み画像をローカルに保存されます。サムネを更新した場合は再読み込みが必要です。

## アバター切り替え設定

VRChat 側で OSC を利用する場合、通常は次の既定値で動作します。

- Host: `127.0.0.1`
- Port: `9000`

OSC を使う場合は設定パネルで Host / Port を調整してください。
API を使う場合は、このアプリでログインして保存済みセッションがある状態で直接切り替えできます。

## 開発

### 技術スタック

- Tauri v2
- Rust
- Vue 3
- TypeScript

### ローカル開発

必要なもの:

- Node.js
- Rust
- Visual Studio Build Tools 2022

依存インストール:

```powershell
npm ci
```

開発起動:

```powershell
npm run tauri dev
```

本番ビルド:

```powershell
npm run tauri build
```

### ビルド成果物

Windows 向け成果物は次に生成されます。

- `src-tauri/target/release/bundle/nsis/`
- `src-tauri/target/release/bundle/msi/`

### Release Workflow

GitHub Actions で Windows ビルドと GitHub Release を作成します。

- Workflow: `.github/workflows/release.yml`
- Trigger: `src/**` または `src-tauri/**` に変更を含む `main` への push、または手動実行
