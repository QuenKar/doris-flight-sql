//! Doris Arrow Flight SQL 客户端实现

use anyhow::{Context, Result};
use arrow::record_batch::RecordBatch;
use arrow_flight::{sql::client::FlightSqlServiceClient, FlightClient, FlightInfo, Ticket};
use arrow_schema::SchemaRef;
use futures::TryStreamExt;
use std::time::Duration;
use tonic::transport::{Channel, Endpoint};
use tracing::{debug, info};

/// Arrow Flight SQL 连接配置
#[derive(Debug, Clone)]
pub struct DorisFlightConfig {
    /// FE 节点的 host
    pub host: String,
    /// Arrow Flight SQL 端口 (fe.conf 中的 arrow_flight_sql_port)
    pub flight_port: u16,
    /// 用户名
    pub username: String,
    /// 密码
    pub password: String,
    /// 可选的数据库名
    pub database: Option<String>,
}

/// Doris Arrow Flight SQL 客户端
pub struct DorisFlightClient {
    /// Flight SQL 客户端 (连接到 FE)
    client: FlightSqlServiceClient<Channel>,
    /// 连接配置
    config: DorisFlightConfig,
    /// Bearer token
    token: Option<String>,
}

impl DorisFlightClient {
    /// 创建新的 Flight SQL 连接
    pub async fn connect(config: DorisFlightConfig) -> Result<Self> {
        let uri = format!("http://{}:{}", config.host, config.flight_port);
        info!("正在连接到 FE: {}", uri);

        // 构建 gRPC 通道
        let endpoint = Endpoint::from_shared(uri.clone())?
            .timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(30))
            .http2_keep_alive_interval(Duration::from_secs(30));

        let channel = endpoint
            .connect()
            .await
            .context("无法连接到 Doris Flight SQL 服务")?;

        // 创建 Flight SQL 客户端
        let mut client = FlightSqlServiceClient::new(channel);

        // 进行认证
        debug!("正在进行认证...");
        let token_bytes = client
            .handshake(&config.username, &config.password)
            .await
            .context("认证失败")?;

        let token = if !token_bytes.is_empty() {
            let t = String::from_utf8_lossy(&token_bytes).to_string();
            client.set_token(t.clone());
            info!("认证成功, token: {}...", &t[..t.len().min(20)]);
            Some(t)
        } else {
            info!("认证成功 (无 token)");
            None
        };

        Ok(Self {
            client,
            config,
            token,
        })
    }

    /// 创建到指定 URI 的 FlightClient
    async fn create_flight_client(&self, uri: &str) -> Result<FlightClient> {
        // 转换 URI 格式: grpc+tcp:// -> http://
        let http_uri = uri
            .replace("grpc+tcp://", "http://")
            .replace("grpc://", "http://");

        debug!("创建 Flight 连接: {} -> {}", uri, http_uri);

        let endpoint = Endpoint::from_shared(http_uri.clone())?
            .timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(30));

        let channel = endpoint
            .connect()
            .await
            .context(format!("无法连接到: {}", http_uri))?;

        let mut client = FlightClient::new(channel);

        // 设置认证 header
        if let Some(ref token) = self.token {
            client.add_header("authorization", &format!("Bearer {}", token))?;
        }

        Ok(client)
    }

    /// 执行 SQL 查询，返回 Arrow RecordBatch 列表
    pub async fn query(&mut self, sql: &str) -> Result<Vec<RecordBatch>> {
        // 如果指定了数据库，先切换
        if let Some(ref db) = self.config.database {
            let use_db = format!("USE {}", db);
            debug!("切换数据库: {}", use_db);
            // 忽略 USE 语句的结果
            let _ = self.execute_internal(&use_db).await;
        }

        self.execute_internal(sql).await
    }

    /// 内部执行方法
    async fn execute_internal(&mut self, sql: &str) -> Result<Vec<RecordBatch>> {
        debug!("执行 SQL: {}", sql);

        // 获取 FlightInfo (从 FE)
        let flight_info = self
            .client
            .execute(sql.to_string(), None)
            .await
            .context("执行查询失败")?;

        debug!(
            "获取到 FlightInfo, endpoints 数量: {}",
            flight_info.endpoint.len()
        );

        // 从所有 endpoints 拉取数据
        self.fetch_all_endpoints(flight_info).await
    }

    /// 从所有 endpoints 拉取数据
    /// 关键：Doris 的 endpoint 可能指向 BE 节点，需要创建新连接
    async fn fetch_all_endpoints(&mut self, flight_info: FlightInfo) -> Result<Vec<RecordBatch>> {
        let mut all_batches = Vec::new();

        for (idx, endpoint) in flight_info.endpoint.iter().enumerate() {
            debug!("处理 endpoint {}/{}", idx + 1, flight_info.endpoint.len());

            // 打印 endpoint 信息
            for loc in &endpoint.location {
                debug!("  Location: {}", loc.uri);
            }

            if let Some(ref ticket) = endpoint.ticket {
                let batches = if endpoint.location.is_empty() {
                    // 没有指定 location，使用 FE 连接
                    debug!("使用 FE 连接获取数据");
                    self.do_get_from_fe(ticket.clone()).await?
                } else {
                    // 有指定 location，需要连接到 BE
                    let location = &endpoint.location[0];
                    let uri = &location.uri;

                    // 如果 URI 为空，使用 FE
                    if uri.is_empty() {
                        debug!("Location URI 为空，使用 FE 连接");
                        self.do_get_from_fe(ticket.clone()).await?
                    } else {
                        debug!("使用 BE 连接获取数据: {}", uri);
                        self.do_get_from_be(uri, ticket.clone()).await?
                    }
                };

                debug!("从 endpoint {} 获取了 {} 个批次", idx + 1, batches.len());
                all_batches.extend(batches);
            }
        }

        Ok(all_batches)
    }

    /// 从 FE 获取数据 (使用 FlightSqlServiceClient)
    async fn do_get_from_fe(&mut self, ticket: Ticket) -> Result<Vec<RecordBatch>> {
        let stream = self
            .client
            .do_get(ticket)
            .await
            .context("从 FE 获取数据流失败")?;

        let batches: Vec<RecordBatch> = stream
            .try_collect()
            .await
            .context("读取 RecordBatch 失败")?;

        Ok(batches)
    }

    /// 从 BE 获取数据 (创建新的 FlightClient)
    async fn do_get_from_be(&self, uri: &str, ticket: Ticket) -> Result<Vec<RecordBatch>> {
        let mut be_client = self.create_flight_client(uri).await?;

        // 发送 do_get 请求 - FlightClient::do_get 已经返回 FlightRecordBatchStream
        let stream = be_client
            .do_get(ticket)
            .await
            .context(format!("从 BE {} 获取数据流失败", uri))?;

        // 收集所有 RecordBatch
        let batches: Vec<RecordBatch> = stream
            .try_collect()
            .await
            .context("读取 RecordBatch 失败")?;

        Ok(batches)
    }

    /// 执行 DDL/DML 语句，返回影响的行数
    pub async fn execute_update(&mut self, sql: &str) -> Result<i64> {
        debug!("执行更新: {}", sql);

        let affected_rows = self
            .client
            .execute_update(sql.to_string(), None)
            .await
            .context("执行更新失败")?;

        Ok(affected_rows)
    }

    /// 获取查询的 Schema
    pub async fn get_schema(&mut self, sql: &str) -> Result<SchemaRef> {
        // 如果指定了数据库，先切换
        if let Some(ref db) = self.config.database {
            let use_db = format!("USE {}", db);
            let _ = self.execute_internal(&use_db).await;
        }

        let flight_info = self
            .client
            .execute(sql.to_string(), None)
            .await
            .context("获取 schema 失败")?;

        let schema = flight_info
            .try_decode_schema()
            .context("解码 schema 失败")?;

        Ok(schema.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "需要运行 Doris 实例"]
    async fn test_connect() {
        let config = DorisFlightConfig {
            host: "127.0.0.1".to_string(),
            flight_port: 8070,
            username: "root".to_string(),
            password: "".to_string(),
            database: Some("demo_db".to_string()),
        };

        let client = DorisFlightClient::connect(config).await;
        assert!(client.is_ok());
    }
}
