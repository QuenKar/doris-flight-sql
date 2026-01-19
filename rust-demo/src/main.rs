//! Apache Doris Arrow Flight SQL Demo
//!
//! 演示如何使用 Rust 通过 Arrow Flight SQL 协议连接 Doris

mod client;

use anyhow::Result;
use arrow::util::pretty::print_batches;
use client::DorisFlightClient;
use tracing::info;

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .init();

    println!("==============================================");
    println!("  Doris Arrow Flight SQL Demo");
    println!("==============================================\n");

    // 配置连接参数
    let config = client::DorisFlightConfig {
        host: "127.0.0.1".to_string(),
        flight_port: 8070,
        username: "root".to_string(),
        password: "".to_string(),
        database: Some("demo_db".to_string()),
    };

    println!("连接配置:");
    println!("  Host: {}:{}", config.host, config.flight_port);
    println!("  User: {}", config.username);
    println!("  Database: {:?}\n", config.database);

    // 建立连接
    info!("正在连接 Doris Arrow Flight SQL 服务...");
    let mut client = DorisFlightClient::connect(config).await?;
    println!("✅ 连接成功!\n");

    // Demo 1: 简单查询
    println!("=== Demo 1: 简单查询 ===");
    demo_simple_query(&mut client).await?;

    // Demo 2: 聚合查询
    println!("\n=== Demo 2: 聚合查询 ===");
    demo_aggregate_query(&mut client).await?;

    // Demo 3: JOIN 查询
    println!("\n=== Demo 3: JOIN 查询 ===");
    demo_join_query(&mut client).await?;

    // Demo 4: 获取表结构
    println!("\n=== Demo 4: 获取表结构 ===");
    demo_get_schema(&mut client).await?;

    println!("\n==============================================");
    println!("  Demo 完成!");
    println!("==============================================");

    Ok(())
}

/// Demo 1: 简单查询
async fn demo_simple_query(client: &mut DorisFlightClient) -> Result<()> {
    let sql = "SELECT * FROM users ORDER BY id LIMIT 10";
    println!("SQL: {}\n", sql);

    let batches = client.query(sql).await?;

    if batches.is_empty() {
        println!("查询结果为空");
    } else {
        print_batches(&batches)?;
        let total_rows: usize = batches.iter().map(|b| b.num_rows()).sum();
        println!("\n共 {} 行数据", total_rows);
    }

    Ok(())
}

/// Demo 2: 聚合查询
async fn demo_aggregate_query(client: &mut DorisFlightClient) -> Result<()> {
    let sql = r#"
        SELECT 
            COUNT(*) as total_users,
            AVG(age) as avg_age,
            MAX(score) as max_score,
            MIN(score) as min_score
        FROM users
    "#;
    println!("SQL: {}\n", sql.trim());

    let batches = client.query(sql).await?;
    print_batches(&batches)?;

    Ok(())
}

/// Demo 3: JOIN 查询
async fn demo_join_query(client: &mut DorisFlightClient) -> Result<()> {
    let sql = r#"
        SELECT 
            u.name,
            o.product_name,
            o.amount,
            o.order_time
        FROM users u
        INNER JOIN orders o ON u.id = o.user_id
        ORDER BY o.amount DESC
    "#;
    println!("SQL: {}\n", sql.trim());

    let batches = client.query(sql).await?;
    print_batches(&batches)?;

    Ok(())
}

/// Demo 4: 获取表结构
async fn demo_get_schema(client: &mut DorisFlightClient) -> Result<()> {
    let sql = "SELECT * FROM users LIMIT 0";
    println!("获取 users 表的 Schema:\n");

    let schema = client.get_schema(sql).await?;

    println!("字段列表:");
    for field in schema.fields() {
        println!(
            "  - {} : {:?} (nullable: {})",
            field.name(),
            field.data_type(),
            field.is_nullable()
        );
    }

    Ok(())
}
