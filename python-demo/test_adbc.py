#!/usr/bin/env python3
"""
Doris Arrow Flight SQL ADBC 测试脚本
参考: https://doris.apache.org/blog/arrow-flight-sql-in-apache-doris-for-10x-faster-data-transfer
"""

import adbc_driver_manager
import adbc_driver_flightsql.dbapi as flight_sql
from datetime import datetime

# 连接配置
FE_HOST = "127.0.0.1"
ARROW_FLIGHT_PORT = 8070
USERNAME = "root"
PASSWORD = ""

# 构建连接 URI
uri = f"grpc://{FE_HOST}:{ARROW_FLIGHT_PORT}"

print("=" * 50)
print("  Doris Arrow Flight SQL ADBC Demo (Python)")
print("=" * 50)
print(f"\n连接配置:")
print(f"  URI: {uri}")
print(f"  User: {USERNAME}")
print(f"  adbc_driver_manager version: {adbc_driver_manager.__version__}")

try:
    # 建立连接
    print("\n正在连接 Doris Arrow Flight SQL 服务...")
    conn = flight_sql.connect(
        uri=uri,
        db_kwargs={
            adbc_driver_manager.DatabaseOptions.USERNAME.value: USERNAME,
            adbc_driver_manager.DatabaseOptions.PASSWORD.value: PASSWORD,
        }
    )
    cursor = conn.cursor()
    print("✅ 连接成功!")

    # 测试 1: 切换数据库
    print("\n=== 测试 1: 切换数据库 ===")
    cursor.execute("USE demo_db;")
    result = cursor.fetchallarrow().to_pandas()
    print(f"结果: {result}")

    # 测试 2: 查询 users 表
    print("\n=== 测试 2: 查询 users 表 ===")
    start_time = datetime.now()
    cursor.execute("SELECT * FROM users ORDER BY id LIMIT 10;")
    arrow_data = cursor.fetchallarrow()
    dataframe = arrow_data.to_pandas()
    elapsed = datetime.now() - start_time
    print(f"耗时: {elapsed}")
    print(f"Arrow 数据大小: {arrow_data.nbytes} bytes")
    print(f"行数: {len(dataframe)}")
    print(dataframe)

    # 测试 3: 聚合查询
    print("\n=== 测试 3: 聚合查询 ===")
    cursor.execute("""
        SELECT 
            COUNT(*) as total_users,
            AVG(age) as avg_age,
            MAX(score) as max_score
        FROM users;
    """)
    result = cursor.fetchallarrow().to_pandas()
    print(result)

    # 测试 4: JOIN 查询
    print("\n=== 测试 4: JOIN 查询 ===")
    cursor.execute("""
        SELECT 
            u.name,
            o.product_name,
            o.amount
        FROM users u
        JOIN orders o ON u.id = o.user_id
        ORDER BY o.amount DESC
        LIMIT 5;
    """)
    result = cursor.fetchallarrow().to_pandas()
    print(result)

    # 测试 5: 使用 fetch_df 直接获取 DataFrame (更快)
    print("\n=== 测试 5: 使用 fetch_df 直接获取 DataFrame ===")
    start_time = datetime.now()
    cursor.execute("SELECT * FROM users;")
    dataframe = cursor.fetch_df()
    elapsed = datetime.now() - start_time
    print(f"耗时: {elapsed}")
    print(dataframe)

    # 关闭连接
    cursor.close()
    conn.close()
    print("\n✅ 所有测试完成!")

except Exception as e:
    print(f"\n❌ 错误: {e}")
    import traceback
    traceback.print_exc()


def main():
    """入口函数，供 uv run 使用"""
    pass  # 代码已在模块级别执行


if __name__ == "__main__":
    main()
