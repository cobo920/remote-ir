# remote-ir

**エアコンなどの家電を操作するための赤外線信号を作る Rust 製ツールです。** 「冷房26℃」などの設定やボタン操作をもとに、発光と休止の長さを JSON で出力します。

同梱のプロファイルは、エアコン用リモコンの Panasonic **A75C3787** と富士通ゼネラル **AR-RFL2J**（信号設定A）に対応しています。メーカー非公式の解析で、公開版の送信タイミングは実機未確認です。

![冷房26℃の設定を remote-ir で波形の JSON に変換。実際に送るときは bto-ir が ADIR01P を通じてエアコンへ送信](docs/flow.svg)

**生成は PC だけで試せます。** 実際の送信には Linux 用の [bto-ir](https://github.com/cobo920/bto-ir) と USB 機器 ADIR01P を使います。

## 冷房26℃の信号を作る

Git と [Rust](https://rust-lang.org/ja/tools/install/) 1.85 以降（Cargo を含む）を用意します。以下は Linux の端末での例です。初回はネット接続が必要です。

```sh
git clone https://github.com/cobo920/remote-ir.git
cd remote-ir
cargo run --locked -- render \
  --profile profiles/panasonic-a75c3787 \
  --state states/a75c3787-cool-26.toml \
  --inspect > /dev/null
```

`--profile` で機種、`--state` で[冷房26℃の設定](states/a75c3787-cool-26.toml)を選びます。`render` は送信しません。`--inspect` で概要を表示し、`> /dev/null` で長い波形データだけを省いています。

**`bytes` が 27、`pulses` が 220 なら成功です。** 27バイトのデータから、発光と休止の組を220個作れました。

## 次にやりたいこと

- [27℃に変えて、信号の違いを見る](docs/usage.md#温度を変えて比べる)
- [富士通の停止やタイマーを試す](docs/usage.md#富士通の操作を選ぶ)
- [USB 送信の準備をする](docs/usage.md#送信の準備) — Linux と GNU Make があれば `make dry-run` で bto-ir を取得し、送信せずに2機種の連携を確認できます。
- [Rust ライブラリとして使う](src/lib.rs) — [テストの実装例](tests/vertical_slice.rs)

## 信号の根拠とライセンス

搬送周波数は開発時から Panasonic が 36.7 kHz、富士通が 38 kHz です。公開実装を参考にした設定値で、純正リモコンの搬送波は直接測定していません。公開時に受信記録から計算し直したのは[発光と休止の長さ](docs/timing.md)です。

[出典と数値の比較](SOURCES.md) · [Panasonic の解析](docs/panasonic.md) · [富士通の解析](docs/fujitsu.md)

自作のコード・資料・データは [MIT License](LICENSE) で配布しています。外部資料と bto-ir にはそれぞれの利用条件が適用されます。
