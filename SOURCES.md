# 赤外線信号の出典と検証範囲

**公開時に搬送周波数の設定は変更していません。** Panasonic A75C3787 は 36,700 Hz、富士通ゼネラル AR-RFL2J は 38,000 Hz です。いずれも公開実装を参考にして使ってきた設定で、純正リモコンの搬送波を直接測った値ではありません。

公開版で計算し直したのは、発光を続ける時間と休止する時間です。純正リモコンの受信時にも上記の周波数を指定し、その値を使って記録のカウント数をマイクロ秒に換算しています。したがって受信記録から搬送周波数を独立に決めることはできません。

## 開発時に参照したもの

調査時の記録に残っている資料と、何のために使ったかを示します。GitHub のリンクは後から照合した版を固定しています。開発当時に読んだコミットや、設定値を最初に決めた順序までは確認できていません。

| 資料 | 参照した内容と、このプロジェクトでの扱い |
| --- | --- |
| IRremoteESP8266 の [Panasonic 定義](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Panasonic.h#L47-L95)・[時間定数](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Panasonic.cpp#L26-L39)・[送信処理](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Panasonic.cpp#L183-L199) | 周波数、2区間の構成、各区間の長さ、ビットの配置、タイミングを検討しました。[検算処理](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Panasonic.cpp#L220-L238)とも比較しました。時計に見えた欄など、この機種で観測した違いは[機種別の記録](docs/panasonic.md)に示しました。 |
| IRremoteESP8266 の [Fujitsu 定義](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Fujitsu.h#L62-L112) | タイマーの11ビットの配置と隣接するフラグを照合しました。38 kHz は既知の実装と受信時の設定に基づく値です。最初にどの資料から採ったのかは不明です。照合した [送信処理](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Fujitsu.cpp#L23-L59) も 38 を指定し、[送信ライブラリ](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/IRsend.cpp#L83-L105) はこの引数を kHz と解釈します。 |
| SmartIR の [AR-RFL7J 用データ](https://github.com/smartHomeHub/SmartIR/blob/3dca407e3c475b57c02c08b97ae521a4ef0bbf43/codes/climate/1290.json) | 別機種とのフレーム比較に使いました。AR-RFL2J のプロファイルへこのファイルを取り込んではいません。 |
| [Panasonic CS-EX221C のサポート資料](https://panasonic.jp/aircon/products/CS-EX221C/support.html) と [ゼネラル](https://www.generalww.com/jp/) の AS-C221LHK-W 仕様書・取扱説明書 | 対象機器、ボタン名、操作の意味を確認しました。信号の説明は非公式の解析です。メーカーによる動作保証はありません。 |
| [AnalysIR の Panasonic 解析例](https://www.analysir.com/blog/2014/12/27/reverse-engineering-panasonic-ac-infrared-protocol/) | 当時の参考資料です。今回、本文を再確認できなかったため、数値の根拠には用いていません。 |

複数区間の扱いと、波形生成と送信を別のツールに分ける設計を検討した際は、[Arduino-IRremote の信号表現の分類](https://github.com/Arduino-IRremote/Arduino-IRremote/blob/5bb595b2615e1d7abeab2b10fb5f29c6cba04e06/README.md#3-ways-to-specify-an-ir-code)（[版別のライセンス](https://github.com/Arduino-IRremote/Arduino-IRremote/blob/5bb595b2615e1d7abeab2b10fb5f29c6cba04e06/README.md#license)）や IRremoteESP8266 の [Daikin](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Daikin.cpp)、[Gree](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Gree.cpp)、[Samsung](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/ir_Samsung.cpp) の送信例も参考にしました。これらの機種への対応を示すものではありません。

## タイミングの比較

下表の時間の単位は µs、搬送周波数の単位は Hz です。数値を2つ並べた欄は発光、休止の順です。開発時と参考実装に共通する数値があっても、個々の値の採用経緯をすべて特定できたわけではありません。

| 機種・項目 | IRremoteESP8266 の照合値 | 開発時 | 公開版 |
| --- | ---: | ---: | ---: |
| Panasonic 搬送周波数 | 36,700 Hz | 36,700 Hz | 36,700 Hz |
| 先頭 | 3,456 / 1,728 | 3,456 / 1,728 | 3,542 / 1,662 |
| データ 0 | 432 / 432 | 432 / 432 | 436 / 490 |
| データ 1 | 432 / 1,296 | 432 / 1,296 | 436 / 1,308 |
| 第一区間末の休止 | 10,000 | 10,000 | 10,027 |
| 最後の休止 | 100,000 | 100,000 | 209,619 |
| 富士通 搬送周波数 | 38,000 Hz | 38,000 Hz | 38,000 Hz |
| 先頭 | 3,324 / 1,574 | 3,324 / 1,574 | 3,342 / 1,605 |
| データ 0 | 448 / 390 | 448 / 390 | 447 / 421 |
| データ 1 | 448 / 1,182 | 448 / 1,182 | 447 / 1,237 |
| 最後の休止 | 最小 8,100 | 100,000 | 202,447 |

Panasonic の参考値は [共通の終端間隔](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/src/IRsend.h#L50) を使っています。富士通の参考値は最小間隔で、開発時の 100,000 µs とは異なります。各終端の発光にはそれぞれデータと同じ発光時間を使います。

公開版では先頭とデータの時間を、旧時間定数を入力に使わずに、受信記録111件のうち条件を満たす80件から推定しました。最後の休止は全件一律で 7,693 カウントでした。これは受信機の記録終了条件かもしれません。再生時の待ち時間として採用しており、純正リモコンの再送周期は未確定です。算出の手順は [timing.md](docs/timing.md)、実際の値は [Panasonic](profiles/panasonic-a75c3787/profile.toml) と [富士通](profiles/fujitsu-ar-rfl2j/profile.toml) のプロファイルにあります。

[ADIR01P の製品仕様](https://bit-trade-one.co.jp/product/module/adir01p/) に記載された対応赤外線周波数は 38 kHz です。Panasonic 用の 36,700 Hz は本ツールで指定する値です。機器が実際に出力する周波数や、メーカーの保証範囲を表すものではありません。**現在のタイミングでの実機動作は未確認です。**

## 公開準備と再監査で照合したデータ

- 復号値の照合には、時間の推定に使った80件に周波数情報のない旧形式2件を加えました。テンプレート17個のうち11個と、固定コマンド21個のうち17個が、手元の記録から復号した値と一致します。残りの作り方と検証範囲は [timing.md](docs/timing.md) と [富士通の解析](docs/fujitsu.md) に記載しました。
- 富士通の停止、左右風向の一段送り、上下風向の一段送り、パワフルの4操作は、それぞれ7バイトが IRremoteESP8266 の [停止・左右・上下のテスト](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/test/ir_Fujitsu_test.cpp#L42-L79) と [パワフルのテスト](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/test/ir_Fujitsu_test.cpp#L659-L660) にある信号と一致しました。4件とも手元の AR-RFL2J の受信記録から同じ値を得られます。別機種で同一の動作を保証するものではありません。
- SmartIR の上記データを復号して照合すると、固定コマンドのうち一致したのは停止だけでした。この値は手元で停止操作を3回記録して確認しました。照合は値の再現性を確かめるためのもので、開発当時の作成過程を証明するものではありません。

## 配布範囲

本リポジトリの自作のコードと資料は [MIT](LICENSE) で提供します。IRremoteESP8266（[LGPL 2.1 の本文](https://github.com/crankyoldgit/IRremoteESP8266/blob/1e2f0f3ef0a93cbf2a8ddb2e95130f8f4c584b3f/LICENSE.txt)）の Panasonic 関連ファイルには Kristian Lauszus 氏、David Conran 氏、Fujitsu 関連ファイルには Jonny Graham 氏、David Conran 氏、siriuslzx 氏の表示があります。SmartIR の [MIT 表示](https://github.com/smartHomeHub/SmartIR/blob/3dca407e3c475b57c02c08b97ae521a4ef0bbf43/LICENSE) は Vassilis Panos 氏です。

上記の外部ソース、テストファイル、SmartIR の配布データ、説明書の本文や図版は同梱しません。`make build` は別プログラムの [bto-ir](https://github.com/cobo920/bto-ir/blob/a4f576bb8a315a2e0aae50950efc68c7e9182426/NOTICE.md) を取得してビルドします。外部の配布物にはそれぞれの条件が適用されます。
