# Doris Arrow Flight SQL Demo

本项目演示如何使用 **ADBC (Arrow Database Connectivity)** 通过 Arrow Flight SQL 协议连接 Apache Doris 数据库，支持 Rust 和 Python 两种语言。

## 项目结构

```
doris-flight-sql/
├── docker-compose.yml       # Doris 集群部署配置
├── fe.conf                  # FE 配置 (启用 Arrow Flight SQL)
├── be.conf                  # BE 配置
├── start.sh                 # 一键启动脚本
├── init_data.sql            # 测试数据初始化
├── init_data.sh             # 数据初始化脚本
├── README.md                # 本文档
├── docs/
│   └── rust-adbc-guide.md   # Rust ADBC 详细指南
├── rust-adbc-demo/          # Rust ADBC 示例
│   ├── Cargo.toml
│   └── src/
│       └── main.rs
└── python-demo/             # Python ADBC 示例
    ├── pyproject.toml
    └── test_adbc.py
```

## 前置要求

- Docker & Docker Compose
- Rust 1.70+ (运行 Rust Demo)
- Python 3.9+ & uv (运行 Python Demo)
- MySQL 客户端 (可选，用于调试)

## 快速开始

### 第一步：部署 Doris 集群

```bash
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
# 使用脚本初始化
chmod +x init_data.sh
./init_data.sh

# 或使用 MySQL 客户端导入
docker exec -i doris-fe mysql -h127.0.0.1 -P9030 -uroot < init_data.sql
```

### 第三步：运行 Demo

#### Rust Demo

```bash
cd rust-adbc-demo
cargo run
```

#### Python Demo

```bash
cd python-demo
uv run test_adbc.py
```

## 预期输出

```
==============================================
  Doris ADBC Demo (Driver Manager)
==============================================

连接配置:
  Host: 127.0.0.1:8070
  User: root
  Database: demo_db

✅ ADBC 连接成功!

=== Demo 1: 简单查询 ===
SQL: SELECT * FROM users ORDER BY id LIMIT 10

+----+---------+---------------------+-----+-------+----------------------+
| id | name    | email               | age | score | created_at           |
+----+---------+---------------------+-----+-------+----------------------+
| 1  | Alice   | alice@example.com   | 28  | 95.5  | 2026-01-19T08:07:00Z |
| 2  | Bob     | bob@example.com     | 32  | 88.0  | 2026-01-19T08:07:00Z |
...
```

## 连接参数说明

| 参数 | 说明 | 默认值 |
|------|------|--------|
| host | Doris FE 节点地址 | 127.0.0.1 |
| port | Arrow Flight SQL 端口 | 8070 |
| username | 用户名 | root |
| password | 密码 | (空) |
| database | 数据库名 | demo_db |

## 核心代码说明

### Rust (ADBC)

```rust
use adbc_core::options::{AdbcVersion, OptionDatabase, OptionValue};
use adbc_core::{Connection, Database, Driver, Statement};
use adbc_driver_manager::ManagedDriver;

// 1. 加载 ADBC Flight SQL 驱动
let driver_path = adbc_driver_flightsql::DRIVER_PATH;
let mut driver = ManagedDriver::load_dynamic_from_filename(
    driver_path, None, AdbcVersion::V110
)?;

// 2. 创建数据库连接
let db = driver.new_database_with_opts([
    (OptionDatabase::Uri, OptionValue::String("grpc://127.0.0.1:8070".into())),
    (OptionDatabase::Username, OptionValue::String("root".into())),
    (OptionDatabase::Password, OptionValue::String("".into())),
])?;

// 3. 建立连接并执行查询
let mut conn = db.new_connection()?;
let mut stmt = conn.new_statement()?;
stmt.set_sql_query("SELECT * FROM users LIMIT 10")?;
let mut reader = stmt.execute()?;

// 4. 处理结果 (Arrow RecordBatch)
while let Some(batch) = reader.next() {
    let batch = batch?;
    // 处理数据...
}
```

### Python (ADBC)

```python
import adbc_driver_flightsql.dbapi as flight_sql
import adbc_driver_manager

# 1. 配置连接参数
uri = "grpc://127.0.0.1:8070"
db_kwargs = {
    adbc_driver_manager.DatabaseOptions.USERNAME.value: "root",
    adbc_driver_manager.DatabaseOptions.PASSWORD.value: "",
    "uri": uri,
}

# 2. 建立连接并执行查询
conn = flight_sql.connect(uri=uri, db_kwargs=db_kwargs)
cursor = conn.cursor()

# 3. 执行 SQL 并获取 Arrow 格式结果
cursor.execute("SELECT * FROM users LIMIT 10")
arrow_table = cursor.fetchallarrow()

# 4. 转换为 Pandas DataFrame
df = arrow_table.to_pandas()
```

## 技术栈

### Arrow Flight SQL vs ADBC

| 概念 | 层次 | 作用 |
|------|------|------|
| **Arrow Flight SQL** | 传输协议 | 定义数据如何在网络上传输 (基于 gRPC) |
| **ADBC** | 编程接口 | 提供统一的数据库访问 API (类似 JDBC) |

本项目使用 **ADBC** 作为编程接口，底层通过 **Arrow Flight SQL** 协议与 Doris 通信。

### 依赖说明

#### Rust

| 依赖 | 版本 | 作用 |
|------|------|------|
| `adbc_core` | 0.22 | ADBC 核心 trait 定义 |
| `adbc_driver_manager` | 0.22 | 驱动管理器 |
| `adbc-driver-flightsql` | 0.1 | Flight SQL 驱动 (含预编译 .so) |
| `arrow` | 57 | Arrow 数据处理 |

#### Python

| 依赖 | 作用 |
|------|------|
| `adbc-driver-manager` | ADBC 驱动管理器 |
| `adbc-driver-flightsql` | Flight SQL 驱动 |
| `pandas` | 数据处理 |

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

# 检查 FE 健康状态
curl http://127.0.0.1:8030/api/bootstrap
```

### Q: 认证失败

Doris 默认 root 用户无密码，如果设置了密码需要在配置中指定。

### Q: 查询结果为空

确保已执行 `init_data.sql` 或 `init_data.sh` 初始化测试数据。

### Q: Rust 编译时时区错误

确保 `arrow` 依赖启用了 `chrono-tz` feature：
```toml
arrow = { version = "57", features = ["prettyprint", "chrono-tz"] }
```

## 清理环境

```bash
# 停止并删除容器
docker-compose down

# 删除数据目录
rm -rf doris-fe-data doris-be-data
```

## 参考链接

- [Apache Doris Arrow Flight SQL 文档](https://doris.apache.org/docs/lakehouse/datalake-analytics/arrow-flight-sql-manual)
- [ADBC 官方文档](https://arrow.apache.org/adbc/)
- [ADBC Rust Driver Manager](https://arrow.apache.org/adbc/current/rust/driver_manager.html)
- [Arrow Flight Rust 文档](https://arrow.apache.org/rust/arrow_flight/index.html)
- [项目详细文档: Rust ADBC 指南](docs/rust-adbc-guide.md)
