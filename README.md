# 高速道路 天気予報シミュレーター

出発地・到着地とルート(高速道路 / 有料回避 / 下道のみ)、巡航速度から、ルート上の各地点の**通過時刻(モンテカルロで±の幅つき)**と、その時間帯の**天気・風向風速・規制の目安**を表示するWebアプリ。

## 機能

- IC・地名検索(Nominatim)、複数代替ルート・経由地指定
- 道路の選択: **高速優先**(OSRM) / **有料道路を避ける**・**下道のみ**(Valhalla)。下道では信号・交差点の損失込みの想定時間を使い、選んだルートの基準速度を速度欄に自動入力。規制の目安も一般道向け(冠水・倒木・峠道など)に切替
- **Google Maps の経路インポート**(経路URLの貼り付け / GPX・KMLファイル)
- 出発時刻 or 到着時刻基準、巡航速度±ばらつきのモンテカルロ試行(2,000回、P10/P50/P90)
- 区間別速度: OSRMの道路種別速度を巡航速度にスケール(市街地・ランプは自動減速)、標高データによる上り勾配減速
- 各地点の天気・気温・降水・風向風速・突風(Open-Meteo、16日先まで)。通過時刻レンジ内の最大値も併記
- 予報値からの規制の目安(強風・大雨・降雪・濃霧)。渋滞・規制区間の手入力反映(km区間+速度)
- **積雪深レイヤー**(気象庁アメダス、毎正時観測): 地図右上のレイヤー切替で表示。0/1/10/30/50/100cm の色分け+凡例、地点クリックで積雪深・観測時刻を表示。初回表示時に取得し、凡例の更新ボタンで再取得

すべてブラウザから公開APIを直接叩くため、**サーバー側の設定・APIキーは不要**。
サーバーは Rust(標準ライブラリのみ・依存クレートなし)の極小静的サーバーで、`index.html` / `wind-utils.js` をバイナリに埋め込んで配信する。イメージ約 500kB、メモリ約 0.4MiB(旧 nginx 構成は約 17MiB)。

## 起動方法

### ローカル(開発)

`index.html` をそのままブラウザで開けます。地名検索は JSONP を使うため、`file://` 直開きでも動作します。

HTTP 配信で開く場合や Docker を使う場合は:

```bash
cargo run --release   # Rust がある場合。PORT=8090 cargo run --release で http://localhost:8090
```

または Docker で:

```bash
docker compose up -d --build
# → http://localhost:8090
```

HTTP サーバーがある環境では `http://localhost:8090` の方が安定します。

### Docker(デプロイ)

```bash
git clone https://github.com/lxzLocus/highway-weather.git
cd highway-weather
docker compose up -d --build
# → http://<ホスト>:8090
```

更新時:

```bash
git pull && docker compose up -d --build
```

### CI済みイメージ(GHCR)を使う場合

main への push で GitHub Actions がイメージをビルドし `ghcr.io/lxzlocus/highway-weather:latest` に push する。デプロイ先では:

```bash
IMAGE=ghcr.io/lxzlocus/highway-weather:latest docker compose up -d
# 更新時
IMAGE=ghcr.io/lxzlocus/highway-weather:latest docker compose pull && \
IMAGE=ghcr.io/lxzlocus/highway-weather:latest docker compose up -d
```

パッケージが private の場合は事前に `docker login ghcr.io`(PAT: `read:packages`)が必要。

## データソース

| 用途 | サービス | 備考 |
|---|---|---|
| ルート(高速優先) | OSRM (router.project-osrm.org / routing.openstreetmap.de) | 区間速度アノテーション使用 |
| ルート(有料回避・下道) | Valhalla (valhalla1.openstreetmap.de) | 公開 OSRM は高速・有料除外に非対応のため。区間速度は案内区間ごとの距離÷想定時間 |
| 天気 | Open-Meteo Forecast API | 16日先まで、複数地点バッチ |
| 標高 | Open-Meteo Elevation API | 90m DEM。トンネルは地形標高になる点に注意 |
| 地名検索 | Nominatim | 日本国内に限定 |
| 積雪深 | 気象庁アメダス (jma.go.jp/bosai/amedas) | 毎正時の map JSON の `snow` (約336地点)。`Access-Control-Allow-Origin: *` のためブラウザから直接取得可 |

リアルタイムの渋滞・規制の無料公開APIは存在しないため(JARTICオープンデータは月次CSV)、公式サイト(ドラぷら / NEXCO中日本 / NEXCO西日本 / JARTIC)へのリンクと手入力方式で対応している。
