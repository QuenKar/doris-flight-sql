# Doris Arrow Flight SQL Demo

本项目演示如何使用 Rust 通过 Arrow Flight SQL 协议连接 Apache Doris 数据库。

## 项目结构

```
doris-flight-sql/
├── docker-compose.yml    # Doris 集群部署配置
├── fe.conf               # FE 配置 (启用 Arrow Flight SQL)
├── be.conf               # BE 配置
├── start.sh              # 一键启动脚本
├── init_data.sql         # 测试数据初始化
├── README.md             # 本文档
└── rust-demo/            # Rust 示例代码
    ├── Cargo.toml
    └── src/
        ├── main.rs       # 主程序
        └── client.rs     # Flight SQL 客户端封装
```

## 前置要求

- Docker & Docker Compose
- Rust (1.70+)
- MySQL 客户端 (可选，用于调试)

## 快速开始

### 第一步：部署 Doris 集群

```bash
cd /data/tencent/bk-base/v4/queryengine/demo/doris-flight-sql

# 给启动脚本添加执行权限
chmod +x start.sh

# 启动 Doris 集群 (首次启动约需 1-2 分钟)
./start.sh
```

成功后会看到：
```
==========================================
  部署完成!
==========================================

连接信息:
  - MySQL 协议:       mysql -h127.0.0.1 -P9030 -uroot
  - Arrow Flight SQL: grpc://127.0.0.1:8070
  - Web UI:           http://localhost:8030
```

### 第二步：初始化测试数据

```bash
# 使用 MySQL 客户端导入测试数据
docker exec -i doris-fe mysql -h127.0.0.1 -P9030 -uroot < init_data.sql

# 或者手动连接后执行
docker exec -it doris-fe mysql -h127.0.0.1 -P9030 -uroot
# 然后粘贴 init_data.sql 的内容
```

### 第三步：运行 Rust Demo

```bash
cd rust-demo

# 编译并运行
cargo run
```

预期输出：
```
==============================================
  Doris Arrow Flight SQL Demo
==============================================

连接配置:
  Host: 127.0.0.1:8070
  User: root
  Database: Some("demo_db")

✅ 连接成功!

=== Demo 1: 简单查询 ===
SQL: SELECT * FROM users ORDER BY id LIMIT 10

+----+---------+---------------------+-----+-------+---------------------+
| id | name    | email               | age | score | created_at          |
+----+---------+---------------------+-----+-------+---------------------+
| 1  | Alice   | alice@example.com   | 28  | 95.5  | 2024-01-19 12:00:00 |
| 2  | Bob     | bob@example.com     | 32  | 88.0  | 2024-01-19 12:00:00 |
...
```

## 连接参数说明

| 参数 | 说明 | 默认值 |
|------|------|--------|
| host | Doris FE 节点地址 | 127.0.0.1 |
| flight_port | Arrow Flight SQL 端口 | 8070 |
| username | 用户名 | root |
| password | 密码 | (空) |
| database | 数据库名 | demo_db |

## 核心代码说明

### 1. 建立连接

```rust
use client::{DorisFlightClient, DorisFlightConfig};

let config = DorisFlightConfig {
    host: "127.0.0.1".to_string(),
    flight_port: 8070,
    username: "root".to_string(),
    password: "".to_string(),
    database: Some("demo_db".to_string()),
};

let mut client = DorisFlightClient::connect(config).await?;
```

### 2. 执行查询

```rust
// 返回 Vec<RecordBatch>
let batches = client.query("SELECT * FROM users").await?;

// 打印结果
arrow::util::pretty::print_batches(&batches)?;
```

### 3. 获取 Schema

```rust
let schema = client.get_schema("SELECT * FROM users LIMIT 0").await?;
for field in schema.fields() {
    println!("{}: {:?}", field.name(), field.data_type());
}
```

### 4. 执行更新

```rust
let affected_rows = client.execute_update("INSERT INTO users VALUES (...)").await?;
```

## 性能对比

| 指标 | MySQL 协议 | Arrow Flight SQL |
|------|-----------|------------------|
| 10 万行读取 | ~2.5s | ~0.3s |
| 100 万行读取 | ~25s | ~2s |
| 数据格式 | 行式 | 列式 (Arrow) |
| 序列化开销 | 高 | 几乎为零 |

## 常见问题

### Q: 连接失败 "connection refused"

确保 Doris 集群已启动并且端口正确：
```bash
# 检查容器状态
docker ps

# 检查端口监听
netstat -tlnp | grep 8070
```

### Q: 认证失败

Doris 默认 root 用户无密码，如果设置了密码需要在配置中指定。

### Q: 查询结果为空

确保已执行 `init_data.sql` 初始化测试数据。

## 清理环境

```bash
# 停止并删除容器
docker-compose down

# 删除数据目录
rm -rf doris-fe-data doris-be-data
```

## 参考链接

- [Apache Doris Arrow Flight SQL 文档](https://doris.apache.org/docs/3.x/db-connect/arrow-flight-sql-connect)
- [Arrow Flight Rust 文档](https://arrow.apache.org/rust/arrow_flight/index.html)
- [ADBC 规范](https://arrow.apache.org/adbc/)
