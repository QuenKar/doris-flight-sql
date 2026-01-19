#!/bin/bash

# 初始化测试数据脚本

echo "正在初始化测试数据..."

# 等待 Doris 完全就绪
sleep 5

# 执行 SQL 初始化
docker exec -i doris-fe mysql -h127.0.0.1 -P9030 -uroot << 'EOF'

-- 创建测试数据库
CREATE DATABASE IF NOT EXISTS demo_db;
USE demo_db;

-- 创建测试表
CREATE TABLE IF NOT EXISTS users (
    id INT NOT NULL,
    name VARCHAR(100),
    email VARCHAR(200),
    age INT,
    score DOUBLE,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
)
DISTRIBUTED BY HASH(id) BUCKETS 3
PROPERTIES (
    "replication_num" = "1"
);

-- 插入测试数据
INSERT INTO users (id, name, email, age, score) VALUES
(1, 'Alice', 'alice@example.com', 28, 95.5),
(2, 'Bob', 'bob@example.com', 32, 88.0),
(3, 'Charlie', 'charlie@example.com', 25, 92.3),
(4, 'Diana', 'diana@example.com', 30, 97.8),
(5, 'Eve', 'eve@example.com', 27, 85.5);

-- 创建订单表
CREATE TABLE IF NOT EXISTS orders (
    order_id BIGINT NOT NULL,
    user_id INT,
    product_name VARCHAR(200),
    amount DECIMAL(10, 2),
    order_time DATETIME
)
DISTRIBUTED BY HASH(order_id) BUCKETS 3
PROPERTIES (
    "replication_num" = "1"
);

-- 插入订单数据
INSERT INTO orders (order_id, user_id, product_name, amount, order_time) VALUES
(1001, 1, 'iPhone 15', 7999.00, '2024-01-15 10:30:00'),
(1002, 2, 'MacBook Pro', 14999.00, '2024-01-16 14:20:00'),
(1003, 1, 'AirPods Pro', 1999.00, '2024-01-17 09:15:00'),
(1004, 3, 'iPad Air', 4799.00, '2024-01-18 16:45:00'),
(1005, 4, 'Apple Watch', 2999.00, '2024-01-19 11:00:00');

-- 验证数据
SELECT '=== users 表数据 ===' AS info;
SELECT * FROM users;

SELECT '=== orders 表数据 ===' AS info;
SELECT * FROM orders;

SELECT '数据初始化完成!' AS status;

EOF

echo ""
echo "✅ 测试数据初始化完成!"
echo ""
