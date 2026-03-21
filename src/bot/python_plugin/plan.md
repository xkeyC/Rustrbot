# RustrBot PyO3 Plugin System — Implementation Plan

> 目标：通过 PyO3 嵌入 CPython，创建 `astrbot-pyo3-interface` 包，兼容 AstrBot Python 插件 API。
> 首要覆盖指令（cmd）插件，同时尽可能兼容 LLM hooks （至少允许插件调用 llm 能力） 。
> 设计中允许修改现有架构，因项目起步阶段，随时可以进行修改。
> Astrbot 支持多种 bot 协议，但本项目暂时只考虑 OneBot v11。
> 插件的配置暂只考虑配置文件模式，本项目暂无 webui。

---

## 整体架构

```
Rustrbot (Rust)
├── packages/
│   └── astrbot_pyo3_interface/    # Python stub 包（通过 PyO3 注入 Python 环境）
│       └── astrbot/
│           ├── __init__.py
│           ├── api/
│           │   ├── __init__.py
│           │   ├── star.py            # Star, Context stub
│           │   └── event/
│           │       ├── __init__.py    # AstrMessageEvent, MessageEventResult
│           │       └── filter/
│           │           └── __init__.py # command(), command_group(), etc.
│           └── core/
│               └── star/
│                   ├── __init__.py
│                   ├── star.py        # StarMetadata, star_registry, star_map
│                   ├── base.py        # Star (带 __init_subclass__ 注册)
│                   └── filter/
│                       ├── __init__.py # HandlerFilter
│                       ├── command.py  # CommandFilter
│                       ├── command_group.py
│                       ├── regex.py
│                       ├── permission.py
│                       └── ...
├── data/
│   └── plugins/                   # 用户插件目录
│       └── my_plugin/
│       |    ├── main.py
│       |   └── metadata.yaml
|       python-venv/ # python 虚拟环境，使用 uv 创建，所有插件共享该环境，初始化时安装 astrbot_pyo3_interface 至该路径。
├── plugin/
│   └── plan.md                    # 本文件
├── src/bot/
│   ├── mod.rs
│   ├── command.rs                 # 现有 Command trait + CommandRegistry
│   ├── handler.rs                 # 现有 MessageHandler
│   ├── event.rs                   # 现有 EventContext
│   └── python_plugin/             # 新增：Python 插件集成模块
│       ├── mod.rs
│       ├── manager.rs             # PythonPluginManager
│       ├── venv.rs                # uv venv 管理
│       ├── loader.rs              # 插件发现/加载/注册
│       ├── dispatcher.rs          # 命令分发 + 响应回传
│       ├── py_event.rs            # PyAstrMessageEvent (PyO3 class)
│       ├── py_result.rs           # PyMessageEventResult (PyO3 class)
│       └── hooks.rs               # LLM hooks 桥接
```

> **路径说明**：
> - `packages/astrbot_pyo3_interface/` — Python stub 包，定义兼容 AstrBot 的 Python API
> - `data/plugins/` — 用户插件目录，每个插件一个子目录
> - `plugin/plan.md` — 本计划文件

---

## Phase 1: 项目基础 & uv venv 管理

- [x] 1.1 创建目录结构：`packages/astrbot_pyo3_interface/`, `data/plugins/`, `plugin/`
- [ ] 1.2 在 `Cargo.toml` 添加 pyo3 依赖：`pyo3 = { version = "0.28.2", features = ["auto-initialize"] }`
- [ ] 1.3 添加 `pyo3-async-runtimes` 依赖（tokio 兼容 async）
- [ ] 1.4 实现 `src/bot/python_plugin/venv.rs`：
    - [ ] `ensure_venv(venv_path, plugin_dir)` — 调用 `uv venv` 创建虚拟环境
    - [ ] `install_deps(venv_path, requirements_path)` — 调用 `uv pip install -r requirements.txt`
    - [ ] `get_python_executable(venv_path)` — 返回 venv 中 python 路径
- [ ] 1.5 实现 PYTHONPATH 管理：将 venv site-packages 和 stub 包路径注入 `pyo3::prepare_freethreaded_python()`

---

## Phase 2: `astrbot-pyo3-interface` Python Stub 包

### 2.1 核心模块 — `astrbot.core.star.star`

- [ ] 2.1.1 `StarMetadata` dataclass（字段：name, author, desc, version, repo, star_cls_type, star_cls, module_path,
  root_dir_name, reserved, activated, config, display_name）
- [ ] 2.1.2 全局变量：`star_registry: list[StarMetadata]`, `star_map: dict[str, StarMetadata]`

### 2.2 核心模块 — `astrbot.core.star.base`（Star 基类）

- [ ] 2.2.1 `Star` 类：
    - [ ] `__init__(self, context, config=None)`
    - [ ] `__init_subclass__` — 自动注册到 `star_map` / `star_registry`
    - [ ] `async initialize(self)` — 空实现
    - [ ] `async terminate(self)` — 空实现
    - [ ] `name`, `author` 类属性

### 2.3 事件模型 — `astrbot.core.message.message_event_result`

- [ ] 2.3.1 `ComponentType` enum（Plain, Image, At, Reply, ...）
- [ ] 2.3.2 `BaseMessageComponent` dataclass（type 字段）
- [ ] 2.3.3 `Plain` 组件（text 字段）
- [ ] 2.3.4 `Image` 组件（url/file 字段）
- [ ] 2.3.5 `At` 组件（qq, name 字段）
- [ ] 2.3.6 `Reply` 组件（id 字段）
- [ ] 2.3.7 `MessageChain` dataclass：
    - [ ] `chain: list[BaseMessageComponent]`
    - [ ] `message(self, msg)` — 添加 Plain
    - [ ] `url_image(self, url)` — 添加 Image
    - [ ] `at(self, name, qq)` — 添加 At
    - [ ] `use_t2i(self, flag)` — 设置 t2i 标记
    - [ ] `get_plain_text(self)` — 提取纯文本
- [ ] 2.3.8 `EventResultType` enum（CONTINUE, STOP）
- [ ] 2.3.9 `ResultContentType` enum（GENERAL_RESULT, LLM_RESULT, ...）
- [ ] 2.3.10 `MessageEventResult(MessageChain)`：
    - [ ] `stop_event(self)` / `continue_event(self)`
    - [ ] `is_stopped(self)` — 检查是否停止事件传播
    - [ ] `set_result_content_type(self, typ)`

### 2.4 事件模型 — `astrbot.core.platform.astr_message_event`

- [ ] 2.4.1 `MessageType` enum（GROUP_MESSAGE, FRIEND_MESSAGE）
- [ ] 2.4.2 `AstrMessageEvent` 类：
    - [ ] `__init__(self, ...)` — 接收 Rust 侧通过 PyO3 注入的内部状态
    - [ ] `get_message_str(self) -> str`
    - [ ] `get_sender_id(self) -> str`
    - [ ] `get_sender_name(self) -> str`
    - [ ] `get_session_id(self) -> str`
    - [ ] `get_group_id(self) -> str`
    - [ ] `get_self_id(self) -> str`
    - [ ] `get_message_type(self) -> MessageType`
    - [ ] `is_private_chat(self) -> bool`
    - [ ] `is_admin(self) -> bool`
    - [ ] `set_result(self, result)` — 存储响应，Rust 侧提取
    - [ ] `get_result(self) -> MessageEventResult | None`
    - [ ] `stop_event(self)` / `continue_event(self)` / `is_stopped(self)`
    - [ ] `make_result(self) -> MessageEventResult`
    - [ ] `plain_result(self, text) -> MessageEventResult`
    - [ ] `image_result(self, url) -> MessageEventResult`
    - [ ] `set_extra(self, key, value)` / `get_extra(self, key, default)`
    - [ ] `is_at_or_wake_command` 属性（bool）

### 2.5 Filter 系统 — `astrbot.core.star.filter`

- [ ] 2.5.1 `HandlerFilter` 抽象基类：`filter(self, event, cfg) -> bool`
- [ ] 2.5.2 `CommandFilter(HandlerFilter)`：
    - [ ] `__init__(self, command_name, alias=None, handler_md=None, parent_command_names=None)`
    - [ ] `filter(self, event, cfg)` — 匹配指令名，解析参数
    - [ ] `get_complete_command_names(self)` — 返回完整指令名列表
- [ ] 2.5.3 `CommandGroupFilter(HandlerFilter)`：
    - [ ] `__init__(self, group_name, alias=None, parent_group=None)`
    - [ ] `add_sub_command_filter(self, filter)`
    - [ ] `filter(self, event, cfg)` — 匹配指令组
- [ ] 2.5.4 `RegexFilter(HandlerFilter)`：正则匹配
- [ ] 2.5.5 `PermissionType` enum（ADMIN, MEMBER）+ `PermissionTypeFilter`
- [ ] 2.5.6 `EventMessageType` enum + `EventMessageTypeFilter`
- [ ] 2.5.7 `CustomFilter` 基类

### 2.6 注册系统 — `astrbot.core.star.register`

- [ ] 2.6.1 `StarHandlerMetadata` dataclass：
    - [ ] fields: event_type, handler_full_name, handler_name, handler_module_path, handler, event_filters, desc
- [ ] 2.6.2 `star_handlers_registry` — 全局 handler 注册表
- [ ] 2.6.3 `register_command()` 装饰器 → 创建 `CommandFilter` + 注册 handler
- [ ] 2.6.4 `register_command_group()` 装饰器 → 创建 `CommandGroupFilter` + 返回 `RegisteringCommandable`
- [ ] 2.6.5 `RegisteringCommandable` 类（用于 `.command()` / `.group()` 级联注册）
- [ ] 2.6.6 `register_regex()` 装饰器
- [ ] 2.6.7 `register_permission_type()` 装饰器
- [ ] 2.6.8 `register_event_message_type()` 装饰器

### 2.7 API 入口 — `astrbot.api`

- [ ] 2.7.1 `astrbot.api.star` — 导出 `Star`, `Context`, `StarMetadata`
- [ ] 2.7.2 `astrbot.api.event` — 导出 `AstrMessageEvent`, `MessageEventResult`
- [ ] 2.7.3 `astrbot.api.event.filter` — 导出所有 filter 装饰器：
    - [ ] `command`, `command_group`, `regex`, `permission_type`
    - [ ] `on_llm_request`, `on_llm_response`, `on_waiting_llm_request`
    - [ ] `on_decorating_result`, `after_message_sent`
    - [ ] `on_plugin_loaded`, `on_plugin_unloaded`
    - [ ] `on_using_llm_tool`, `on_llm_tool_respond`
    - [ ] `llm_tool`

---

## Phase 3: Rust 侧 — PythonPluginManager

### 3.1 模块结构

- [ ] 3.1.1 创建 `src/bot/python_plugin/mod.rs` — 模块声明 + re-exports
- [ ] 3.1.2 创建 `src/bot/python_plugin/manager.rs` — `PythonPluginManager`

### 3.2 `PythonPluginManager`

- [ ] 3.2.1 struct 定义：
  ```rust
  pub struct PythonPluginManager {
      venv_path: PathBuf,
      plugins_dir: PathBuf,
      stub_path: PathBuf,         // astrbot-pyo3-interface 包路径
      admin_ids: Vec<String>,
      loaded_plugins: HashMap<String, LoadedPlugin>,
  }
  ```
- [ ] 3.2.2 `LoadedPlugin` struct：
  ```rust
  struct LoadedPlugin {
      name: String,
      module_path: String,
      py_module: PyObject,        // Python module object
      commands: Vec<PythonCommandEntry>,
      metadata: PluginMetadata,
  }
  ```
- [ ] 3.2.3 `PythonCommandEntry` struct：
  ```rust
  struct PythonCommandEntry {
      name: String,
      aliases: HashSet<String>,
      handler: PyObject,          // Python callable
      admin_only: bool,
      desc: String,
  }
  ```

### 3.3 插件加载流程

- [ ] 3.3.1 `PythonPluginManager::init()` — 调用 venv 管理，设置 Python 环境
- [ ] 3.3.2 `PythonPluginManager::scan_plugins()` — 扫描 `plugins/*/main.py`
- [ ] 3.3.3 `PythonPluginManager::load_plugin(module_path)` — 导入 Python 模块
- [ ] 3.3.4 从 `star_map` 收集已注册的 `Star` 子类
- [ ] 3.3.5 遍历 `Star` 子类方法，提取带 `_astrbot_cmd` 属性的 handler
- [ ] 3.3.6 将 handler 注册为 `PythonCommand` 到 `CommandRegistry`
- [ ] 3.3.7 加载 `metadata.yaml` 读取插件元数据
- [ ] 3.3.8 调用 `plugin.initialize()`

---

## Phase 4: Rust 侧 — PyO3 桥接类

### 4.1 `PyAstrMessageEvent`（#[pyclass]）

- [ ] 4.1.1 封装 `Arc<EventContext>` 引用
- [ ] 4.1.2 暴露 Python 方法：
    - [ ] `get_message_str()` → 从 `EventContext.msg()` 获取
    - [ ] `get_sender_id()` → `EventContext.user_id()`
    - [ ] `get_sender_name()` → `EventContext.msg().sender.nickname`
    - [ ] `get_group_id()` → `EventContext.group_id()`
    - [ ] `is_private_chat()` → `EventContext.is_private()`
    - [ ] `is_admin()` → 检查 admin_ids
    - [ ] `set_result(result)` → 存储 `PyMessageEventResult`
    - [ ] `get_result()` → 返回存储的 result
    - [ ] `stop_event()` / `continue_event()` / `is_stopped()`
    - [ ] `make_result()` → 创建空 `PyMessageEventResult`
    - [ ] `plain_result(text)` → 创建文本 result
    - [ ] `image_result(url)` → 创建图片 result
    - [ ] `set_extra(key, value)` / `get_extra(key, default)` — 使用 Python dict
    - [ ] `is_at_or_wake_command` 属性 → `true`（已通过触发检查）

### 4.2 `PyMessageEventResult`（#[pyclass]）

- [ ] 4.2.1 内部存储 `chain: Vec<String>` (纯文本链) 和 `stopped: bool`
- [ ] 4.2.2 方法：
    - [ ] `message(self, text)` — 添加文本
    - [ ] `url_image(self, url)` — 添加图片（标记）
    - [ ] `use_t2i(self, flag)`
    - [ ] `stop_event(self)` → 设置 stopped
    - [ ] `is_stopped(self)` → 返回 stopped
    - [ ] `get_plain_text(self)` → 返回合并文本

### 4.3 命令桥接

- [ ] 4.3.1 `PythonCommand` struct 实现 `Command` trait：
  ```rust
  struct PythonCommand {
      name: String,
      desc: String,
      aliases: Vec<String>,
      handler: PyObject,
      plugin_manager: Arc<PythonPluginManager>,
  }
  ```
- [ ] 4.3.2 `PythonCommand::execute()`：
    - [ ] `Python::with_gil()` 获取 GIL
    - [ ] 创建 `PyAstrMessageEvent`
    - [ ] 调用 Python handler（async 函数用 `pyo3-async-runtimes`）
    - [ ] 从 `PyAstrMessageEvent` 提取 result
    - [ ] 通过 `EventContext.send_message()` 发送响应
    - [ ] 返回 `CommandResult`

---

## Phase 5: LLM Hooks 桥接

### 5.1 Provider 实体 stub（Python 侧）

- [ ] 5.1.1 `ProviderRequest` dataclass：
    - [ ] 字段: prompt, session_id, image_urls, func_tool, contexts, system_prompt, conversation, tool_calls_result,
      model
- [ ] 5.1.2 `LLMResponse` dataclass：
    - [ ] 字段: role, result_chain, tools_call_args, tools_call_name, tools_call_ids, reasoning_content,
      completion_text, is_chunk
- [ ] 5.1.3 `FunctionTool` dataclass：
    - [ ] 字段: name, description, parameters, handler, active
- [ ] 5.1.4 `ToolSet` dataclass：
    - [ ] 字段: tools: list[FunctionTool]
    - [ ] 方法: add_tool, remove_tool, get_tool, openai_schema

### 5.2 LLM Hook 装饰器（Python 侧）

- [ ] 5.2.1 `on_llm_request()` — 注册到 `EventType::OnLLMRequestEvent`
- [ ] 5.2.2 `on_llm_response()` — 注册到 `EventType::OnLLMResponseEvent`
- [ ] 5.2.3 `on_waiting_llm_request()` — 注册到 `EventType::OnWaitingLLMRequestEvent`
- [ ] 5.2.4 `on_decorating_result()` — 注册到 `EventType::OnDecoratingResultEvent`
- [ ] 5.2.5 `after_message_sent()` — 注册到 `EventType::OnAfterMessageSentEvent`
- [ ] 5.2.6 `on_using_llm_tool()` — 注册到 `EventType::OnUsingLLMToolEvent`
- [ ] 5.2.7 `on_llm_tool_respond()` — 注册到 `EventType::OnLLMToolRespondEvent`
- [ ] 5.2.8 `llm_tool()` — 注册函数调用工具

### 5.3 Hook 调度（Rust 侧）

- [ ] 5.3.1 定义 `HookType` enum（对应 EventType）
- [ ] 5.3.2 `PythonPluginManager::dispatch_hook(hook_type, event, extra_args)`：
    - [ ] 遍历注册了该 hook 的 Python handler
    - [ ] 构造参数（PyAstrMessageEvent + 可选 ProviderRequest/LLMResponse）
    - [ ] 调用 Python handler
    - [ ] 处理返回值（修改 ProviderRequest / 设置 MessageEventResult）
- [ ] 5.3.3 集成点 — 修改 `handler.rs`：
    - [ ] 在 LLM 调用前触发 `OnWaitingLLMRequestEvent` / `OnLLMRequestEvent`
    - [ ] 在 LLM 响应后触发 `OnLLMResponseEvent`
    - [ ] 在消息发送前触发 `OnDecoratingResultEvent`
    - [ ] 在消息发送后触发 `OnAfterMessageSentEvent`
    - [ ] 在工具调用前后触发 `OnUsingLLMToolEvent` / `OnLLMToolRespondEvent`

### 5.4 Context API（Python 侧）

- [ ] 5.4.1 `Context` 类（Python 协议，Rust 侧实现）：
    - [ ] `get_config(self, umo=None)` → 返回配置 dict
    - [ ] `get_all_stars(self)` → 返回已加载插件列表
    - [ ] `get_registered_star(self, name)` → 返回 StarMetadata
    - [ ] `send_message(self, session, message_chain)` → 主动发送消息

---

## Phase 6: 现有接口兼容性修改

### 6.1 `CommandRegistry` 扩展

- [ ] 6.1.1 添加 `register_python_commands(pm: &PythonPluginManager)` 方法
- [ ] 6.1.2 添加 `unregister_by_prefix(prefix: &str)` 用于插件重载时清理旧命令
- [ ] 6.1.3 考虑 `Command` trait 添加 `source() -> CommandSource` 方法区分 Rust/Python 命令

### 6.2 `EventContext` 扩展

- [ ] 6.2.1 添加 `clone_for_python() -> Arc<EventContext>` 提供给 PyO3 使用
- [ ] 6.2.2 添加 `admin_ids` 引用（用于 `is_admin()` 检查）
- [ ] 6.2.3 添加 `sender_name()` 访问器

### 6.3 `MessageHandler` 集成

- [ ] 6.3.1 在 `MessageHandler::new()` 中初始化 `PythonPluginManager`
- [ ] 6.3.2 在 `on_message()` 中：先检查 Rust 命令，再检查 Python 命令
- [ ] 6.3.3 或者：让 Python 命令直接注册到同一 `CommandRegistry`（推荐）

### 6.4 `BotServerBuilder` 集成

- [ ] 6.4.1 添加 `add_python_plugin_manager(pm: PythonPluginManager)` 方法
- [ ] 6.4.2 在 `loop_server()` 启动前加载所有 Python 插件

---

## Phase 7: 测试 & 示例

### 7.1 示例 Python 插件

- [ ] 7.1.1 创建 `data/plugins/hello/` 示例插件：
  ```python
  # main.py
  from astrbot.api import star
  from astrbot.api.event import AstrMessageEvent, filter, MessageEventResult

  class Main(star.Star):
      @filter.command("hello")
      async def hello(self, event: AstrMessageEvent):
          event.set_result(MessageEventResult().message("Hello from Python!"))

      @filter.command("ping")
      async def ping(self, event: AstrMessageEvent):
          event.set_result(event.plain_result("Python pong!"))
  ```
- [ ] 7.1.2 `metadata.yaml`
- [ ] 7.1.3 `requirements.txt`（可为空）

### 7.2 LLM Hook 示例插件

- [ ] 7.2.1 创建示例插件展示 `@filter.on_llm_request()` 用法
- [ ] 7.2.2 创建示例插件展示 `@filter.on_llm_response()` 用法

### 7.3 端到端测试

- [ ] 7.3.1 测试：uv venv 创建 + 依赖安装
- [ ] 7.3.2 测试：插件发现 + 模块加载
- [ ] 7.3.3 测试：`@filter.command()` 注册 → 命令触发 → 响应回传
- [ ] 7.3.4 测试：指令组（`@filter.command_group` + `.command()`）
- [ ] 7.3.5 测试：插件异常隔离（崩溃不影响 bot）
- [ ] 7.3.6 测试：插件重载

### 7.4 `cargo fmt` + `cargo clippy`

- [ ] 7.4.1 `cargo fmt -- --check` 通过
- [ ] 7.4.2 `cargo clippy -- -D warnings` 通过
- [ ] 7.4.3 `cargo test` 通过

---

## 依赖总结

### Rust 新增依赖

```toml
[dependencies]
pyo3 = { version = "v0.28", features = ["auto-initialize"] }
pyo3-async-runtimes = { version = "v0.28.2", features = ["tokio-runtime"] }
```

### Python 环境需求

- Python 3.12+（通过 uv 管理）
- 无需额外 pip 包（stub 包由 Rust 侧注入）

---

## 设计决策记录

| 决策                                  | 理由                                 |
|-------------------------------------|------------------------------------|
| 创建独立 `astrbot-pyo3-interface` 包     | 隔离 Python stub 代码，便于维护和版本管理        |
| Stub 包通过 Rust 注入 PYTHONPATH         | 无需 pip install，减少部署复杂度             |
| Python 命令注册到同一 `CommandRegistry`    | 统一分发路径，无需修改核心循环                    |
| PyO3 class 封装 Rust EventContext     | Python 插件通过熟悉的 API 操作，Rust 侧控制实际发送 |
| GIL 在每个命令调用时获取释放                    | 简单可靠；后续可优化为 per-plugin 解释器         |
| LLM hooks 通过 `dispatch_hook()` 统一分发 | 与指令分发对称，易扩展新 hook 类型               |
