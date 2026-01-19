//! Apache Doris ADBC Demo
//!
//! 使用 ADBC Driver Manager 通过 Arrow Flight SQL 连接 Doris
//!
//! 参考: https://arrow.apache.org/adbc/current/rust/driver_manager.html

use adbc_core::options::AdbcVersion;
use adbc_core::{Connection, Database, Driver, Optionable, Statement};
use adbc_driver_manager::ManagedDriver;
use anyhow::{Context, Result};
use arrow::record_batch::RecordBatch;
use arrow::util::pretty::print_batches;
use tracing::info;

fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt().with_env_filter("info").init();

    println!("==============================================");
    println!("  Doris ADBC Demo (Driver Manager)");
    println!("==============================================\n");

    // 连接配置
    let host = "127.0.0.1";
    let port = 8070;
    let username = "root";
    let password = "";
    let database = "demo_db";

    println!("连接配置:");
    println!("  Host: {}:{}", host, port);
    println!("  User: {}", username);
    println!("  Database: {}\n", database);

    // 获取驱动路径 (由 adbc-driver-flightsql crate 提供)
    let driver_path = adbc_driver_flightsql::DRIVER_PATH;
    info!("ADBC 驱动路径: {}", driver_path);

    // 加载驱动
    info!("正在加载 ADBC 驱动...");
    let mut driver =
        ManagedDriver::load_dynamic_from_filename(driver_path, None, AdbcVersion::V110)
            .context("加载 ADBC 驱动失败")?;
    info!("驱动加载成功!");

    // 创建数据库连接 - 使用 with_options 方式
    info!("正在创建数据库连接...");
    let uri = format!("grpc://{}:{}", host, port);

    use adbc_core::options::{OptionDatabase, OptionValue};

    // 使用 new_database_with_opts 设置初始选项
    let db = driver
        .new_database_with_opts([
            (OptionDatabase::Uri, OptionValue::String(uri)),
            (
                OptionDatabase::Username,
                OptionValue::String(username.to_string()),
            ),
            (
                OptionDatabase::Password,
                OptionValue::String(password.to_string()),
            ),
        ])
        .context("创建数据库失败")?;

    // 创建连接
    let mut conn = db.new_connection().context("创建连接失败")?;
    println!("✅ ADBC 连接成功!\n");

    // Demo 1: 切换数据库
    println!("=== 切换数据库 ===");
    execute_query(&mut conn, &format!("USE {}", database))?;

    // Demo 2: 简单查询
    println!("\n=== Demo 1: 简单查询 ===");
    let sql = "SELECT * FROM users ORDER BY id LIMIT 10";
    println!("SQL: {}\n", sql);
    execute_query(&mut conn, sql)?;

    // Demo 3: 聚合查询
    println!("\n=== Demo 2: 聚合查询 ===");
    let sql = "SELECT COUNT(*) as total, AVG(age) as avg_age, MAX(score) as max_score FROM users";
    println!("SQL: {}\n", sql);
    execute_query(&mut conn, sql)?;

    // Demo 4: JOIN 查询
    println!("\n=== Demo 3: JOIN 查询 ===");
    let sql = "SELECT u.name, o.product_name, o.amount FROM users u \
               JOIN orders o ON u.id = o.user_id ORDER BY o.amount DESC LIMIT 10";
    println!("SQL: {}\n", sql);
    execute_query(&mut conn, sql)?;

    println!("\n==============================================");
    println!("  Demo 完成!");
    println!("==============================================");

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

    // 收集所有批次
    let mut batches: Vec<RecordBatch> = Vec::new();
    while let Some(result) = reader.next() {
        let batch: RecordBatch = result.context("读取结果失败")?;
        batches.push(batch);
    }

    if batches.is_empty() {
        println!("(无结果或执行成功)");
    } else {
        print_batches(&batches)?;
        let total: usize = batches.iter().map(|b: &RecordBatch| b.num_rows()).sum();
        println!("\n共 {} 行", total);
    }

    Ok(())
}
