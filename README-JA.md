# Sunlight

Sunlightは、SunshineおよびMoonlight互換ストリーミングを通じて、ヘッドレスのMac StudioをMacBook Proへストリーミングします。

## クイックスタート

### 0. 各Macでの初回のみ必要な前提条件

Xcode Command Line ToolsとHomebrewがすでにインストールされている場合は、このブロックをスキップしてください。

```bash
xcode-select --install
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
```

続行する前に、Xcodeインストーラの完了を待ってください。セットアップスクリプトはRustとビルド依存関係を独自にインストールします。このブロックでインストールするのはXcode Command Line ToolsとHomebrewだけです。

### 1. Mac Studio（サーバー）

Mac Studioでターミナルを開き、次を実行してください。

```bash
git clone https://github.com/t-kawata/sunlight.git
cd sunlight
sudo bash install-sunshine.sh
```

`sudo bash install-sunshine.sh` はMac Studioにおける唯一の入口です。Sunshine、仮想ディスプレイ用ヘルパー、ピン留めされた`libvirtualhid`入力ブローカー、Sunshineの設定（`keyboard = enabled` と `mouse = enabled` を含む）、日本語入力ソース、およびLaunchAgentsをインストールし、入力ブローカー自身を修復・検証します。Mac Studioで追加コマンドを実行する必要はありません。その後、以下の2つの理由で一時停止します。

1. macOSの「画面収録」と「アクセシビリティ」の両方で、Sunshineが有効になっていることを確認します。
2. インストーラをSunshine Web UIのペアリングプロンプトで待機させたままにします。

このターミナルは開いたままにしてください。インストーラは、以下のTCCおよびペアリングのプロンプトを待機しています。閉じるとスクリプトにSIGHUPが送られ、最終的な状態の同期と再起動がスキップされます。誤って閉じた場合は、`sudo bash install-sunshine.sh`を再実行してください。**Mac Studioはまだ再起動しないでください。** LaunchAgentsは直ちに起動します。再起動が必要なのは、インストール完了後のコールドブート受け入れ確認を行うときだけです。

### 2. MacBook Pro（クライアント）

MacBook Proでターミナルを開き、次を実行してください。

```bash
git clone https://github.com/t-kawata/sunlight.git
cd sunlight
bash setup-sunlight.sh
~/.local/bin/sunlight
```

`setup-sunlight.sh`はビルドツールをインストールし、ピン留めされた`vendor/moonlight-common-c`サブモジュールを初期化し、テストを実行し、リリースビルドされたクライアントをビルドし、`~/.local/bin/sunlight`にインストールします。**別途`cargo build`を実行する必要はありません。**

クライアントはローカルネットワークをスキャンし、ホストの一覧を表示します。SpaceキーでMac Studioを選択し、Enterキーを押してください。次が表示されます。

```text
Open https://<Mac-Studio-IP>:47990 and enter PIN <pin>
```

そのURLを開き、Sunshine Web UIを作成またはサインインし、PINを入力してペアリングを承認してください。

サーバーインストーラが `Sunshine capture is ready.` と `Sunshine input is ready.` の両方を表示してから先へ進んでください。Web UI上部に `No screen capture permission` や `Unable to find display or encoder` が表示されている場合は、まだペアリングしないでください。システム設定の「画面収録」と「アクセシビリティ」の両方で `/opt/homebrew/bin/sunshine` が有効になっているか確認してください。表示されない場合は、両リストの「+」からSunshineを追加してください。

画面収録が許可されても入力が効くとは限りません。Sunshineはキーボードとマウスのイベントを `VirtualHIDBroker` デーモン経由で送ります。このデーモンが停止していると、映像だけが映り、マウスクリックもキー入力もすべて無視されます。サーバーインストーラはTCC再起動後と完了前にブローカーを起動・検証し、Sunshine設定に `keyboard = enabled` と `mouse = enabled` を書き込みます。Mac Studioでブローカー用コマンドを手動実行する必要はありません。インストーラが入力を検証できない場合は、成功と偽らず停止します。

Mac Studioにキーボードが接続されていなくても、インストーラはストリーム入力のキーボード種別をJIS（type 42）に固定します。Sunshineに小さなヘルパーを読み込ませ、合成されたキーイベントをJISレイアウトとして扱わせるため、クライアントの物理JISキー位置がJISの文字になります。Secure Input中（パスワード欄など）だけは例外で、macOSがイベントタップを止めます。JISの¥キーは、MoonlightのWindows VK空間に本物の¥キーのコードが無いため、私設のF13センチネルとして送られます。ヘルパーが本物の¥キーに戻すため、Option+¥で`\`、`]`キーで`]`が正しく入力されます。

### 3. サーバーインストールの完了

Mac Studioのターミナルに戻り、ペアリングプロンプトでEnterキーを押してください。インストーラがペアリング状態を同期し、完了します。

クライアントが接続し、ストリーミングウィンドウを開きます。ウィンドウは通常のウィンドウとして表示され、自動ではフルスクリーン化されません。フルスクリーンにする場合はタイトルバーの緑ボタンを押してください。

### Mac Studioが検出されない場合

チェックインされた例からhostsファイルを作成し、IPを置換してください。

```bash
cp hosts.example.json hosts.json
# Mac StudioのIPを hosts.json に記入
~/.local/bin/sunlight --hosts hosts.json
```

ファイルはJSON配列です。

```json
[
  { "ip": "192.168.1.20", "name": "Mac Studio" },
  { "ip": "192.168.1.21", "name": "Backup Studio" }
]
```

`ip`は必須です。`name`は任意です。`name`が省略された場合は、サーバーのホスト名またはIPが使用されます。

## 日常利用

このセクションは、2回目以降の接続用です。クイックスタートのスクリプトを再実行しないでください。

### 起動と接続

1. **Mac Studio: 何もする必要はありません。** Sunshineと仮想ディスプレイは、Mac Studioの起動時またはユーザーのログイン時にLaunchAgentとして自動的に起動します。クライアントを同じローカルネットワークに接続してください。
2. **MacBook Pro:** ターミナルを開き、次を実行してください。

   ```bash
   ~/.local/bin/sunlight
   ```

   Mac Studioが検出されない場合は、代わりにhostsファイルを使用してください。

   ```bash
   ~/.local/bin/sunlight --hosts hosts.json
   ```

3. 矢印キーとSpaceキーで各Mac Studioを選択し、Enterキーを押してください。選択した各サーバーは、独自のストリーミングウィンドウで開きます。
4. キーボードとマウスでMac Studioを通常どおり操作してください。2本指の横スワイプは、ホストにCommand+[（戻る）またはCommand+]（進む）として送信されるため、ホストがネイティブのトラックパッドジェスチャを受け取らなくてもブラウザの履歴を移動できます。

### 日本語キーボード

Moonlightはキーの物理位置を送るため、ホストは自身の入力ソースで入力します。両方のMacを同じ配列系統（JIS同士、またはUS同士）に揃えてください。`install-sunshine.sh`はMac Studioを日本語入力ソースにします。「かな」キーはMac Studio自身の「かな」キーとして送られるため、ホストが日本語入力に切り替わります。ローマ字を入力すると、ホストがかなに変換します。

「英数」キーにはMoonlightのキー表現がなく、ホスト側の入力バックエンド（libvirtualhid）にも対応するコードがないため、そのままでは送信できません。代わりに「かな」を短時間（500ms以内）に2回押してください。1回目でホストが日本語入力に切り替わり、2回目でホストがABCを選択します。これが英数の代替動作です。`install-sunshine.sh`はMac Studioで日本語入力ソースとABCの両方を有効化し、`setup-sunlight.sh`もMacBook Proで両方を有効化するため、追加の設定は不要です。ABCに戻すときは、メニューバーの入力ソースメニューからABCを選ぶ方法もあります（フルスクリーン時はポインタを画面上端へ移動するとメニューバーが現れます）。

### Spaceの切り替え

- Spaceをスワイプで離れると、そのストリームが停止し、帯域を節約します。
- 戻ると、ストリームは500ms後に自動的に再接続します。
- ストリーミングウィンドウを閉じると、そのMac Studioから切断されます。

### MacBook Proクライアントの終了

すべてのストリームを終了するには、すべてのストリーミングウィンドウを閉じ、次に`sunlight`を起動したターミナルでCtrl+Cを押してください。再度接続するには、`~/.local/bin/sunlight`を再実行してください。

### ストリーム品質

初期値は30fps／5Mbpsです。MacBook Proで`-f/--fps`と`-b/--bitrate`を使って変更できます。

```bash
~/.local/bin/sunlight -f 60 -b 15
~/.local/bin/sunlight -f 20 -b 2
```

`-f`は10〜120fpsを受け付けます。`-b`は1〜50Mbpsを受け付け、選択したすべてのホストに適用されます。

`-i`／`--idr-refresh-ms`はクライアントがホストに新しいキーフレームを要求する間隔を制御します（100〜60000ミリ秒、初期値500）。短くすると壊れた画面の回復は速くなりますが、通信量が増えます。長くすると帯域は節約できますが、乱れが長く残ります。

```bash
~/.local/bin/sunlight -i 1500
~/.local/bin/sunlight --idr-refresh-ms 1500
```

`--verbose`を指定すると、イベントごとのデバッグログ（すべてのキーボードイベントやデコーダーのコールバック）を出力します。指定しない場合はそれらの診断ログは出力されませんが、通常の警告は引き続き表示されます。

1920×1080での実用的な範囲は次のとおりです。

| 用途 | 設定 | 体感 |
|---|---|---|
| LANでの文字中心の作業 | 30fps／15〜20Mbps | 文字が鮮明。ブラウザやエディタにはこれを推奨 |
| 通常操作 | 30fps／5Mbps | 使用可能ですが、小さい文字は柔らかいままです |
| 弱いネットワーク | 20〜30fps／2〜3Mbps | 読めますが、文字は柔らかくなります |
| 画面確認中心 | 10fps／1Mbps | 使用可能ですが、操作感は鈍くなります |
| 10fps未満または1Mbps未満 | 非推奨 | 文字が潰れ、IDRの再送でカクつきます |

文字が恒久的にぼやける場合、原因はデコーダではなくビットレートです。H.264はVNCのように静止画を徐々に精細化しません。まず`-b`を上げてください。

fpsを下げるだけでは帯域はあまり節約できません。弱いネットワークでは、まず`-b`を下げ、動きの滑らかさよりも安定性が重要な場合にだけ`-f`も下げてください。

## オプション：1台のMacでのローカルE2Eテスト

通常のクライアント／サーバー利用には必要ありません。

```bash
git clone https://github.com/t-kawata/sunlight.git
cd sunlight
bash setup-local-e2e.sh
```

スクリプトはクライアント、Sunshine、`qtbase`、およびピン留めされた`libvirtualhid`ブローカーを準備し、必要に応じてmacOSの許可をリクエストし、ループバックE2Eスイート全体を実行します。Sunshineはテスト中のみ起動し、終了時に停止します。`setup-local-e2e.sh`はSunshineをデーモン化しません。

仮想ディスプレイはテスト中、macOSのメインディスプレイに昇格されます。これにより、注入されたマウス座標が対象ウィンドウに到達します。アプリ限定のCoreGraphics設定により、ヘルパーが終了すると元のレイアウトが復元されます。

## 表示される可能性のあるプロンプト

それ以外の処理はすべてスクリプトが担当します。次のプロンプトが表示された場合のみ、それに従ってください。

- **macOS管理者パスワード：** サーバーインストーラと`libvirtualhid`ブローカーのインストールで使用されます。Sunshineサービスのパスワードではありません。
- **画面収録およびアクセシビリティのダイアログ：** 承認してください。インストーラがSunshineと入力ブローカーを再起動し、画面キャプチャと入力を検証します。Web UIに `No screen capture permission` が残っている場合は、システム設定の「画面収録」と「アクセシビリティ」の両方で `/opt/homebrew/bin/sunshine` が有効か確認してください。入力しただけでは許可されません。映像は映るのにマウスとキーボードが効かない場合は、Mac Studioで `sudo bash install-sunshine.sh` を再実行してください。ブローカーの修復、設定へのキーボード／マウス入力の再有効化、Sunshineの再起動と再検証をインストーラが行います。macOSが再起動を必要とすると表示した場合は、ターミナルを再起動し、同じコマンドを再実行してください。
- **Sunshine Web UIのペアリング：** クライアントが表示したPINを入力し、承認してから、サーバーインストーラでEnterキーを押してください。
- **HomebrewまたはXcode Command Line Toolsが見つからない場合：** スクリプトは停止し、実行すべき1つのインストールコマンドを表示します。それを実行し、同じスクリプトを再実行してください。

手動でのDMGダウンロード、システム設定の操作、launchdコマンド、またはSunshineサービスのセットアップは必要ありません。許可を再リクエストする必要がある場合は、次を実行してください。

```bash
bash setup-local-e2e.sh --request-tcc
```

## スクリプトがインストールするもの

- クライアントセットアップはRust、Xcode Command Line Tools、Homebrew、`cmake`、`openssl@3`、`pkg-config`をインストールし、リリースクライアントをビルドし、テストを実行します。
- サーバーセットアップはSunshine、仮想ディスプレイ用ヘルパー、SunshineのLaunchAgents、およびLizardByteの`libvirtualhid`ブローカーをインストールします。
- ローカルE2EセットアップはSunshine、`qtbase`、および同じブローカーをインストールし、テストスイートを実行します。

ブローカーはローカルパスからではなく、ピン留めされたリリースから取得されます。

- バージョン：`v2026.1209.17.19`
- URL：`https://github.com/LizardByte/libvirtualhid/releases/download/v2026.1209.17.19/libvirtualhid-macOS-universal.dmg`
- SHA-256：`ca7c5afecdc3109756376db3d980408d5c6ea7426ed8fa7be15f9d94441fc16e`

バンドルは`~/Library/Caches/sunlight`配下にキャッシュされ、SHA-256で検証され、読み取り専用でマウントされます。インストールせずに事前に取得または監査するには、次のコマンドを実行してください。

```bash
bash setup-local-e2e.sh --download-only
```

`libvirtualhid`のマシンライセンスは仮想ゲームパッドに必要です。Sunlightが使用するキーボードとマウスの経路では、このライセンスは必要ありません。ただし、ブローカーデーモンが実行中でなければなりません。ブローカーが停止すると、映像は正常でも入力は完全に無効になります。これはライセンスの問題ではありません。

## トラブルシューティング：映像は映るが入力が効かない

映像が映っても入力が効かない場合は、`VirtualHIDBroker` デーモンが停止しているか、Sunshineにアクセシビリティが許可されていないか、Sunshine設定でキーボード／マウス入力が無効になっています。Mac Studioでの修復コマンドはインストーラ自身だけです。

```bash
sudo bash install-sunshine.sh
```

インストーラがブローカーをインストールまたは再起動し、両方のSunshine設定ツリーに `keyboard = enabled` と `mouse = enabled` を書き込み、Sunshineを再起動して、キャプチャと入力を検証します。ブローカーが実行中でSunshineに入力初期化の失敗が無い場合にのみ `Sunshine input is ready.` を表示します。`--check` コマンド、`launchctl` コマンド、Web UIのInputトグルは不要で、インストーラがすべてを所有します。人間が行うことは、スクリプトが求める2つのmacOS許可とPIN承認だけです。

映像が引き伸ばされて見える場合、クライアントはアスペクト比を保つためにレターボックス表示を行います。文字がぼやけたままの場合、ストリームは壊れているのではなく帯域制限を受けています。ビットレートを上げてください（LANでは `-b 15` または `-b 20`）。SunshineのmacOSエンコーダは自発的にキーフレームを送らないため、クライアントは2.5秒ごとにキーフレームを要求します。この更新により、静止した画面も再び鮮明になります。デコードエラーが起きた場合は即座に新しいキーフレームを要求し、壊れたフレームを破棄するため、ブロック状の乱れは再接続まで残らず自己修復します。

## 手動ビルドとテスト

開発専用です。通常のセットアップでは上記のスクリプトを使用してください。

```bash
git submodule update --init --recursive
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
bash tests/test_installer_logic.sh
cargo build --release --locked
```

実際のループバックE2Eテストは、ローカルのSunshine、仮想ディスプレイ、ブローカー、およびTCCの状態を必要とするため、`#[ignore]`が付けられています。

```bash
cargo test --test e2e_contract -- --ignored
```

## アーキテクチャ

- **Mac Studio:** Sunshineと、リポジトリにチェックインされたCGVirtualDisplayヘルパー。
- **MacBook Pro:** `sunlight`はmDNSまたはhosts JSONを使用してホストを検出し、GameStreamの5フェーズを通じてペアリングし、選択されたホストごとに1つのストリーミングウィンドウを開きます。
- **オクルージョン：** スワイプで離れたSpaceは`LiStopConnection`を停止します。戻ると500msのリトライループが開始します。

E2Eハーネスは、開始したすべてのプロセスを所有します。再起動されたSunshineインスタンスはPIDファイルを通じて終了され、`/tmp/sunlight-e2e.*`配下のテスト設定パスにのみマッチし、本番のSunshineプロセスには決してマッチしません。TCCの同意は、SIPがTCCデータベースを保護しているため、プログラムでは付与できません。スクリプトはシステムダイアログをリクエストし、結果を検出して待機します。

## コールドブート受け入れ基準（C-03b）

LoginWindow（uid 0）のScreenCaptureKitとアクセシビリティは、macOS TCCのゲートです。ユニットテストでグリーンと主張することはできません。

1. モニターやキーボードを取り付けずにMac Studioを再起動します。
2. ログイン前にMacBook Proから接続します。
3. ログイン画面がストリーミングされ、ログインが完了し、クライアントが500msのリトライループ内で復旧すれば合格です。
4. OSがuid 0でのキャプチャを拒否する場合は、画面収録とアクセシビリティについてMDM PPPCを展開するか、自動ログインを有効にしてください。
