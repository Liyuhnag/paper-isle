# 天气数据小记

在 Python 中，既可以用 `requests` 下载数据，也可以用内置的 `urllib`。拿到响应后，先看 `status_code`，再调用 `json()` 读取内容。

## 整理观测记录

从 `temperature`、`humidity` 和 `wind_speed` 中选出需要的字段，把当天的记录保存到 `observations/2026/12/31/morning.json`。

> 字段名区分大小写，`cityName` 和 `city_name` 是两个不同的字段。

写笔记时，用双反引号可以原样展示 `` `temperature` ``。
