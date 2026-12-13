# remote-ir

エアコンの冷房を26℃から27℃に変えると、リモコンが送るデータのどこが変わるでしょうか。
`remote-ir` は機種ごとの規則と目標の設定を読み込み、赤外線信号のもとになるバイト列と、赤外線を点滅させる時間の列を生成するRust製のCLI・ライブラリです。

**信号の生成とテストにはリモコンも送信機も要りません。** 操作を試すときは、送信を行わない `render` から始めてください。

このプロジェクトは非公式です。各社の製品名は対象機器を識別するために記載しています。

**`remote-ir` の最初のプロファイルから、搬送周波数の設定は変えていません。** Panasonic は 36,700 Hz、富士通ゼネラルは 38,000 Hz です。開発時には公開実装を参考にしました。両機種の設定は、[IRremoteESP8266 の Panasonic 定義](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Panasonic.h#L48) と [Fujitsu 送信処理](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Fujitsu.cpp#L53-L59) の値とも一致します。純正リモコンの搬送波は直接測定していません。

公開時に計算し直したのは発光・休止の長さです。**新しいタイミングでは実機の動作を確認していません。** [出典と開発時からの変更点](SOURCES.md) および [受信記録からの算出方法](docs/timing.md) を参照してください。

## まずは26℃と27℃を比べる

RustとCargoを用意し、リポジトリのルートで実行します。Rustの指定は1.85以上（Edition 2024）、動作確認は1.94です。初回は依存パッケージを取得します。以下のコマンドはPOSIXシェル向けです。

```sh
cargo test --locked
cargo run --quiet --locked -- profile validate profiles/panasonic-a75c3787

cargo run --quiet --locked -- render \
  --profile profiles/panasonic-a75c3787 \
  --state states/a75c3787-cool-26.toml \
  --inspect > /dev/null

cargo run --quiet --locked -- render \
  --profile profiles/panasonic-a75c3787 \
  --state states/a75c3787-cool-26.toml \
  --set temperature=27 --inspect > /dev/null
```

`--inspect` は決定した設定とバイト列（`frame`）を標準エラーに表示します。上の例では長いJSONを省くため、標準出力だけを捨てています。JSONを残すには、`> /dev/null` を `--output cool-26.json` などに置き換えます。出力先に同名のファイルがあれば上書きします。

| 比較箇所（先頭を0とする） | 26℃ | 27℃ |
|---|---|---|
| バイト14の温度フィールド | `34` | `36` |
| バイト26のチェックサム | `DE` | `E0` |

この例で変わるのは上の2バイトだけです。値は16進数で、温度を1ビット左にずらすので、1℃上げると温度の値もチェックサムも2増えます。どちらも27バイト、点灯と消灯の組は220組です。[Panasonicの解析メモ](docs/panasonic.md)でフィールドの配置を追えます。

## 操作を選ぶ

Panasonic A75C3787 は操作が `set-state` だけなので、名前を省略できます。Fujitsu General AR-RFL2J（信号設定A）は複数の操作があり、`--operation` で選びます。

```sh
cargo run --quiet --locked -- profile validate profiles/fujitsu-ar-rfl2j

cargo run --quiet --locked -- render \
  --profile profiles/fujitsu-ar-rfl2j --operation set-state \
  --state states/ar-rfl2j-cool-24-auto.toml \
  --set temperature=24.5 --inspect > /dev/null

cargo run --quiet --locked -- render \
  --profile profiles/fujitsu-ar-rfl2j --operation stop \
  --inspect > /dev/null
```

最初の操作は冷房の設定全体を18バイトで表します。次の停止操作は7バイトで、状態ファイルを使いません。操作とフレームの対応は[Fujitsuの解析メモ](docs/fujitsu.md)にまとめています。

### 状態ファイルの選び方

[`states/`](states/) はテスト用の入力例です。目的に近いファイルを選び、変えたい項目だけ `--set 名前=値` で指定できます。複数回指定したときは後の値が優先されます。

| 操作 | 入力例 |
|---|---|
| Panasonic `set-state` | [冷房26℃](states/a75c3787-cool-26.toml) |
| Fujitsu `set-state` | [冷房24.5℃](states/ar-rfl2j-cool-24_5-auto.toml) |
| Fujitsu `set-settings` | [音声通知を切る](states/ar-rfl2j-settings-voice-off.toml) |
| Fujitsu `set-daily-comfort` | [毎日快適を入れる](states/ar-rfl2j-daily-comfort-on.toml) |
| Fujitsu `set-sleep-timer` | [おやすみ1時間](states/ar-rfl2j-sleep-1h-running.toml) |
| Fujitsu `set-clock-timer` | [60分後に切る](states/ar-rfl2j-off-timer-60m.toml) |
| Fujitsu `cancel-timer` | [タイマーを取り消す](states/ar-rfl2j-settings-default.toml) |

TOMLの温度は機種によって型が異なります。Panasonicでは整数の `temperature = 26`、Fujitsuでは列挙値の文字列 `temperature = "24.5"` と書きます。使用できる値と操作は、[Panasonicのプロファイル](profiles/panasonic-a75c3787/profile.toml)と[Fujitsuのプロファイル](profiles/fujitsu-ar-rfl2j/profile.toml)を参照してください。手元で調整した状態ファイルの保存には、Gitの追跡対象から外した `local/` を使えます。

## 検証できること

- `profile validate` はプロファイルの構造、参照先、テンプレートの長さなどを調べます。`render` は入力値を検査し、設定間の制約を適用します。たとえばPanasonicでパワフルを有効にすると、エコナビを無効にしたことが診断に表示されます。
- `profiles/` にはリモコン信号から復号した値をもとにしたテンプレートと、信号を組み立てる規則があります。[Panasonicのテスト](tests/vertical_slice.rs)と[Fujitsuのテスト](tests/fujitsu_ar_rfl2j.rs)で、生成結果を既知のバイト列や規則と照合します。生の受信記録は含みません。固定波形の読み込みテストには、架空のテレビ用に作った3組の数値を使います。
- 一部の設定は実測点の間を規則から推定しています。たとえばFujitsuの音量は1・4・7で確認し、2・3・5・6は規則から生成します。室内機での受信や動作はこのテストの対象外です。両機種とも過去に一部の動作を確認しました。公開版では発光と休止の時間を計算し直したため、現在の値での実機動作は未確認です。

## 送信機と組み合わせる場合

`render` のJSONは `bto-ir-timings` 形式です。`frequency_hz` が搬送周波数、`pulses_us` が点灯と消灯の長さの組（マイクロ秒）です。

`send` だけが Linux 用の [bto-ir](https://github.com/cobo920/bto-ir) を起動し、この JSON を標準入力に渡します。`render`、`profile validate`、テストには `bto-ir` は不要です。サブモジュールの取得も要りません。

### 2機種の連携を一度に試す

Linux に Rust と GNU Make があれば、リポジトリのルートで次のコマンドを実行してください。初回はネットワーク接続が必要です。

```sh
make dry-run
```

[Makefile](Makefile) は `remote-ir` をビルドし、[検証した bto-ir 0.2.0](https://github.com/cobo920/bto-ir/commit/a4f576bb8a315a2e0aae50950efc68c7e9182426) をコミット指定で取得して `target/bto-ir-cli/` にインストールします。普段使っているコマンドは置き換えません。次に Panasonic の冷房26℃と富士通の停止の例を順に `--dry-run` で処理します。USB 機器を開かずに、生成した波形を CLI が受け取れるところまで確認できます。`make build` なら両方の準備までで止まります。

### 一つの設定を詳しく調べる

上の準備を済ませたら、次のように `--inspect` を付けると設定とバイト列も確認できます。

```sh
./target/release/remote-ir send \
  --profile profiles/panasonic-a75c3787 \
  --state states/a75c3787-cool-26.toml \
  --bto-ir ./target/bto-ir-cli/bin/bto-ir \
  --inspect --dry-run
```

この例の結果は 36,700 Hz、220 組、合計 468,570 µs です。合計には末尾の休止 209,619 µs を含みます。機器のカウント数に丸める前の入力値を足したもので、実機で測った所要時間は未確認です。

`cargo clean` で `target/` を削除すると、そこに置いた CLI も消えます。すでに `PATH` に `bto-ir` がある場合は、`--bto-ir` の指定を省けます。

`send` は `--dry-run` と `--execute` のどちらか一方を必須とします。**`--execute` は実際に送信します。** 目標状態は入力ファイルと引数から決まり、室内機の現在値は読み取りません。特にトグル操作は繰り返すと元の状態に戻ることがあります。

## ライセンスと参考資料

自作のコード、プロファイル、検証用データ、解説は [MIT License](LICENSE) で配布します。参考にした外部資料、ライブラリ、別途取得する `bto-ir` にはそれぞれの条件が適用されます。参照した箇所と実測・推定の区別は [出典一覧](SOURCES.md) にまとめました。

- [Panasonic A75C3787 の解析](docs/panasonic.md)
- [富士通ゼネラル AR-RFL2J の解析](docs/fujitsu.md)
- [時間の推定方法と参考実装](docs/timing.md)
