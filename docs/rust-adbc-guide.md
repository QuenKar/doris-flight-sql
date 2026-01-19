# Rust 使用 ADBC 协议连接 Apache Doris 指南

本文档介绍如何在 Rust 中使用 ADBC (Arrow Database Connectivity) 协议连接 Apache Doris 数据库，实现高性能的列式数据传输。

## 目录

- [概述](#概述)
- [前置条件](#前置条件)
- [依赖配置](#依赖配置)
- [核心概念](#核心概念)
- [完整示例](#完整示例)
- [API 详解](#api-详解)
- [常见问题](#常见问题)

## 概述

### 什么是 ADBC？

ADBC (Arrow Database Connectivity) 是 Apache Arrow 项目提供的数据库连接标准，类似于 ODBC/JDBC，但专为列式数据设计。它的主要优势：

- **零拷贝传输**：数据以 Arrow 格式传输，避免序列化/反序列化开销
- **高性能**：相比传统 MySQL 协议，数据传输速度提升 10 倍以上
- **跨语言统一**：Python、Rust、Go、C++ 等语言使用相同的 API 抽象

### Doris 的 Arrow Flight SQL 支持

Apache Doris 从 2.1 版本开始支持 Arrow Flight SQL 协议，通过 FE 节点的 `arrow_flight_sql_port`（默认 8070）提供服务。

## 前置条件

1. **Doris 集群**：版本 >= 2.1，已启用 Arrow Flight SQL
2. **Rust 环境**：Rust 1.70+
3. **Doris 配置**：确保 `fe.conf` 中配置了 `arrow_flight_sql_port = 8070`

## 依赖配置

在 `Cargo.toml` 中添加以下依赖：

```toml
[package]
name = "doris-adbc-demo"
version = "0.1.0"
edition = "2021"

[dependencies]
# ADBC 核心库和驱动管理器
adbc_core = "0.22"
adbc_driver_manager = "0.22"

# ADBC Flight SQL 驱动 (包含预编译的 .so 文件)
adbc-driver-flightsql = "0.1"

# Arrow 相关
arrow = { version = "57", features = ["prettyprint", "chrono-tz"] }
arrow-array = { version = "57", features = ["chrono-tz"] }
arrow-schema = "57"

# 错误处理
anyhow = "1"

# 日志 (可选)
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

### 关键依赖说明

| 依赖 | 作用 |
|------|------|
| `adbc_core` | ADBC 核心 trait 定义 (Driver, Database, Connection, Statement) |
| `adbc_driver_manager` | 驱动管理器，负责加载和管理 ADBC 驱动 |
| `adbc-driver-flightsql` | Flight SQL 驱动，提供预编译的 `libadbc_driver_flightsql.so` 共享库 |

## 核心概念

ADBC 采用分层架构：

```
┌─────────────────────────────────────────┐
│              应用代码                    │
├─────────────────────────────────────────┤
│           Driver Manager                 │
│    (adbc_driver_manager::ManagedDriver) │
├─────────────────────────────────────────┤
│           Flight SQL Driver              │
│      (libadbc_driver_flightsql.so)      │
├─────────────────────────────────────────┤
│              Doris FE                    │
│         (Arrow Flight SQL)              │
└─────────────────────────────────────────┘
```

### 主要组件

1. **Driver** - 驱动入口，用于创建数据库连接
2. **Database** - 数据库实例，包含连接配置
3. **Connection** - 数据库连接，用于执行操作
4. **Statement** - SQL 语句，用于执行查询

## 完整示例

```rust
use adbc_core::options::AdbcVersion;
use adbc_core::{Connection, Database, Driver, Statement};
use adbc_driver_manager::ManagedDriver;
use anyhow::{Context, Result};
use arrow::record_batch::RecordBatch;
use arrow::util::pretty::print_batches;

fn main() -> Result<()> {
    // ========== 1. 连接配置 ==========
    let host = "127.0.0.1";
    let port = 8070;  // Doris Arrow Flight SQL 端口
    let username = "root";
    let password = "";
    let database = "demo_db";

    // ========== 2. 加载 ADBC 驱动 ==========
    // adbc-driver-flightsql crate 提供预编译的 .so 路径
    let driver_path = adbc_driver_flightsql::DRIVER_PATH;
    
    let mut driver = ManagedDriver::load_dynamic_from_filename(
        driver_path,
        None,
        AdbcVersion::V110,
    ).context("加载 ADBC 驱动失败")?;

    // ========== 3. 创建数据库连接 ==========
    use adbc_core::options::{OptionDatabase, OptionValue};
    
    let uri = format!("grpc://{}:{}", host, port);
    
    let db = driver.new_database_with_opts([
        (OptionDatabase::Uri, OptionValue::String(uri)),
        (OptionDatabase::Username, OptionValue::String(username.to_string())),
        (OptionDatabase::Password, OptionValue::String(password.to_string())),
    ]).context("创建数据库失败")?;

    // ========== 4. 建立连接 ==========
    let mut conn = db.new_connection().context("创建连接失败")?;

    // ========== 5. 切换数据库 ==========
    execute_query(&mut conn, &format!("USE {}", database))?;

    // ========== 6. 执行查询 ==========
    let sql = "SELECT * FROM users ORDER BY id LIMIT 10";
    execute_query(&mut conn, sql)?;

    Ok(())
}

/// 执行查询并打印结果
fn execute_query<C: Connection>(conn: &mut C, sql: &str) -> Result<()> {
    // 创建语句
    let mut stmt = conn.new_statement().context("创建语句失败")?;

    // 设置 SQL
    stmt.set_sql_query(sql).context("设置 SQL 失败")?;

    // 执行查询并获取结果读取器
    let mut reader = stmt.execute().context("执行查询失败")?;

    // 收集所有 RecordBatch
    let mut batches: Vec<RecordBatch> = Vec::new();
    while let Some(result) = reader.next() {
        let batch = result.context("读取结果失败")?;
        batches.push(batch);
    }

    // 打印结果
    if !batches.is_empty() {
        print_batches(&batches)?;
        let total: usize = batches.iter().map(|b| b.num_rows()).sum();
        println!("共 {} 行", total);
    }

    Ok(())
}
```

## API 详解

### 1. 加载驱动

```rust
use adbc_driver_manager::ManagedDriver;
use adbc_core::options::AdbcVersion;

// 方式一：使用 adbc-driver-flightsql crate 提供的路径
let driver_path = adbc_driver_flightsql::DRIVER_PATH;

// 方式二：手动指定 .so 路径
// let driver_path = "/path/to/libadbc_driver_flightsql.so";

let mut driver = ManagedDriver::load_dynamic_from_filename(
    driver_path,
    None,           // 入口函数名，None 使用默认值
    AdbcVersion::V110,
)?;
```

### 2. 配置数据库连接

```rust
use adbc_core::options::{OptionDatabase, OptionValue};

let db = driver.new_database_with_opts([
    // 必需：gRPC 连接 URI
    (OptionDatabase::Uri, OptionValue::String("grpc://127.0.0.1:8070".to_string())),
    
    // 认证信息
    (OptionDatabase::Username, OptionValue::String("root".to_string())),
    (OptionDatabase::Password, OptionValue::String("".to_string())),
])?;
```

### 3. 执行查询

```rust
use adbc_core::{Connection, Statement};

// 创建连接
let mut conn = db.new_connection()?;

// 创建语句
let mut stmt = conn.new_statement()?;

// 设置 SQL
stmt.set_sql_query("SELECT * FROM users LIMIT 10")?;

// 执行并获取结果
let mut reader = stmt.execute()?;

// 迭代结果 (Arrow RecordBatch)
while let Some(result) = reader.next() {
    let batch: RecordBatch = result?;
    // 处理数据...
}
```

### 4. 处理 Arrow 数据

```rust
use arrow::array::{Int32Array, StringArray};
use arrow::record_batch::RecordBatch;

fn process_batch(batch: &RecordBatch) {
    // 获取 Schema
    let schema = batch.schema();
    println!("列数: {}", schema.fields().len());

    // 按列名访问数据
    if let Some(col) = batch.column_by_name("id") {
        let ids = col.as_any().downcast_ref::<Int32Array>().unwrap();
        for i in 0..ids.len() {
            println!("id: {}", ids.value(i));
        }
    }

    // 按索引访问数据
    let name_col = batch.column(1);
    let names = name_col.as_any().downcast_ref::<StringArray>().unwrap();
    for i in 0..names.len() {
        println!("name: {}", names.value(i));
    }
}
```

## 运行示例

```bash
# 进入项目目录
cd rust-adbc-demo

# 编译并运行
cargo run

# 输出示例:
# ==============================================
#   Doris ADBC Demo (Driver Manager)
# ==============================================
# 
# ✅ ADBC 连接成功!
# 
# +----+---------+---------------------+-----+-------+----------------------+
# | id | name    | email               | age | score | created_at           |
# +----+---------+---------------------+-----+-------+----------------------+
# | 1  | Alice   | alice@example.com   | 28  | 95.5  | 2026-01-19T08:07:00Z |
# | 2  | Bob     | bob@example.com     | 32  | 88.0  | 2026-01-19T08:07:00Z |
# ...
```

## 常见问题

### Q1: 编译时找不到 `libadbc_driver_flightsql.so`

**原因**：`adbc-driver-flightsql` crate 会在编译时下载预编译的驱动

**解决**：确保网络畅通，或手动下载驱动并指定路径

### Q2: 连接超时

**检查项**：
1. Doris FE 是否正常运行
2. `arrow_flight_sql_port` 是否配置正确（默认 8070）
3. 防火墙是否放行该端口

```bash
# 检查端口
curl -v http://127.0.0.1:8070
```

### Q3: 认证失败

**解决**：检查用户名密码是否正确，Doris 默认 root 用户无密码

### Q4: 时区解析错误

**错误信息**：`Invalid timezone "Etc/UTC": only offset based timezones supported`

**解决**：在 `Cargo.toml` 中为 arrow 添加 `chrono-tz` feature：

```toml
arrow = { version = "57", features = ["prettyprint", "chrono-tz"] }
```

## 参考资料

- [Apache ADBC 官方文档](https://arrow.apache.org/adbc/)
- [ADBC Rust Driver Manager](https://arrow.apache.org/adbc/current/rust/driver_manager.html)
- [Doris Arrow Flight SQL 文档](https://doris.apache.org/docs/lakehouse/datalake-analytics/arrow-flight-sql-manual)
- [Apache Arrow Rust 文档](https://docs.rs/arrow)
