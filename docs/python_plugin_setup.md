# Python 插件系统配置

## 快速开始

### 方式一：使用 uv（推荐）

1. 安装 uv：
```bash
# Windows
powershell -c "irm https://astral.sh/uv/install.ps1 | iex"

# macOS/Linux
curl -LsSf https://astral.sh/uv/install.sh | sh
```

2. 启动 RustrBot，它会自动创建 Python 虚拟环境并安装依赖。

### 方式二：使用系统 Python

如果没有 uv，RustrBot 会自动尝试使用系统 Python 创建 venv。

确保系统已安装 Python 3.8+：
```bash
python --version
# 或
python3 --version
```

## 配置文件

在 `config/base.toml` 中添加：

```toml
[python_plugin]
enabled = true
# python_path = "/path/to/python"  # 可选：指定自定义 Python 路径
# use_uv = true                    # 可选：强制使用/不使用 uv
```

### 配置选项

- `enabled`: 是否启用 Python 插件系统（默认：true）
- `python_path`: 指定 Python 可执行文件路径（可选）
- `use_uv`: 是否使用 uv（可选，默认自动检测）

## 禁用 Python 插件

如果不需要 Python 插件功能，可以在配置中禁用：

```toml
[python_plugin]
enabled = false
```

## 故障排除

### 错误：执行 uv venv 失败

**原因**：系统没有安装 uv 且没有可用的 Python。

**解决方案**：
1. 安装 uv（推荐）
2. 或安装 Python 3.8+
3. 或在配置中禁用 Python 插件

### 错误：找不到 Python

**解决方案**：
在配置中指定 Python 路径：
```toml
[python_plugin]
python_path = "C:\\Python39\\python.exe"  # Windows
# 或
python_path = "/usr/bin/python3"          # Linux/macOS
```

## 测试

运行测试：
```bash
cargo test --package Rustrbot --lib bot::python_plugin
```

运行需要真实 Python 环境的集成测试：
```bash
cargo test --package Rustrbot --lib bot::python_plugin -- --ignored
```
