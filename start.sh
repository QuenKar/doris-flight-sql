#!/bin/bash

# Doris 部署启动脚本

set -e

echo "=========================================="
echo "  Apache Doris + Arrow Flight SQL 部署"
echo "=========================================="

# 创建数据目录
mkdir -p doris-fe-data doris-be-data

# 启动 Docker Compose
echo "[1/4] 启动 Doris 集群..."
docker-compose up -d

# 等待 FE 启动
echo "[2/4] 等待 FE 服务启动 (约 30-60 秒)..."
sleep 30

# 检查 FE 状态
for i in {1..30}; do
    if curl -s http://localhost:8030/api/bootstrap > /dev/null 2>&1; then
        echo "FE 服务已就绪!"
        break
    fi
    echo "等待 FE 启动... ($i/30)"
    sleep 5
done

# 添加 BE 节点
echo "[3/4] 注册 BE 节点..."
sleep 10

# 使用 MySQL 客户端添加 BE
docker exec doris-fe mysql -h127.0.0.1 -P9030 -uroot -e "ALTER SYSTEM ADD BACKEND 'doris-be:9050';" 2>/dev/null || echo "BE 可能已注册"

# 等待 BE 启动
echo "[4/4] 等待 BE 服务就绪..."
sleep 15

# 检查集群状态
echo ""
echo "=========================================="
echo "  集群状态检查"
echo "=========================================="

docker exec doris-fe mysql -h127.0.0.1 -P9030 -uroot -e "SHOW BACKENDS\G"

echo ""
echo "=========================================="
echo "  部署完成!"
echo "=========================================="
echo ""
echo "连接信息:"
echo "  - MySQL 协议:       mysql -h127.0.0.1 -P9030 -uroot"
echo "  - Arrow Flight SQL: grpc://127.0.0.1:8070"
echo "  - Web UI:           http://localhost:8030"
echo ""
echo "下一步: 运行 Rust demo"
echo "  cd rust-demo && cargo run"
echo ""
