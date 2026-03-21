use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use anyhow::Result;
use pyo3::prelude::*;
use tracing::{info, warn, error};

use super::loader::{discover_plugins, LoadedPlugin, PluginInfo, PythonCommandEntry};
use super::py_event::PyAstrMessageEvent;
use crate::bot::event::EventContext;

use crate::bot::command::CommandRegistry;

pub struct PythonPluginManager {
    venv_path: PathBuf,
    plugins_dir: PathBuf,
    stub_path: PathBuf,
    admin_ids: Vec<String>,
    pub loaded_plugins: Arc<RwLock<HashMap<String, LoadedPlugin>>>,
}

impl PythonPluginManager {
    pub fn new(
        venv_path: PathBuf,
        plugins_dir: PathBuf,
        stub_path: PathBuf,
        admin_ids: Vec<String>,
    ) -> Self {
        Self {
            venv_path,
            plugins_dir,
            stub_path,
            admin_ids,
            loaded_plugins: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn init(&self, project_root: &Path) -> Result<()> {
        info!("初始化 Python 插件管理器...");

        super::venv::init_python_env(
            &self.venv_path,
            &self.plugins_dir,
            &self.stub_path,
            project_root,
        )?;

        info!("Python 插件管理器初始化完成");
        Ok(())
    }

    pub fn load_all_plugins(&self, command_registry: &CommandRegistry) -> Result<Vec<String>> {
        let plugin_infos = discover_plugins(&self.plugins_dir)?;
        let mut loaded_names = Vec::new();

        for info in plugin_infos {
            match self.load_plugin(&info, command_registry) {
                Ok(plugin) => {
                    let name = plugin.name.clone();
                    let mut plugins = self.loaded_plugins.write().expect("failed to write plugins");
                    plugins.insert(name.clone(), plugin);
                    drop(plugins);
                    loaded_names.push(name);
                }
                Err(e) => {
                    error!("加载插件 {} 失败: {}", info.name, e);
                }
            }
        }

        info!("成功加载 {} 个 Python 插件", loaded_names.len());
        Ok(loaded_names)
    }

    fn load_plugin(&self, info: &PluginInfo, command_registry: &CommandRegistry) -> Result<LoadedPlugin> {
        info!("加载插件: {} (from {:?})", info.name, info.dir);

        Python::attach(|py| {
            let sys = py.import("sys")?;
            let path = sys.getattr("path")?;
            
            let site_packages = super::venv::get_site_packages(&self.venv_path)?;
            let site_packages_str = site_packages.to_string_lossy().to_string();
            if !path.contains(&site_packages_str)? {
                info!("添加 site-packages 到 sys.path: {}", site_packages_str);
                path.call_method1("insert", (0, &site_packages_str))?;
            }

            let stub_abs = if self.stub_path.is_absolute() {
                self.stub_path.clone()
            } else {
                std::env::current_dir().unwrap_or_default().join(&self.stub_path)
            };
            let stub_str = stub_abs.to_string_lossy().to_string();
            if !path.contains(&stub_str)? {
                path.call_method1("insert", (0, &stub_str))?;
            }

            let plugin_parent = info.dir.parent().unwrap_or(&info.dir);
            let plugin_parent_str = plugin_parent.to_string_lossy().to_string();
            if !path.contains(&plugin_parent_str)? {
                path.call_method1("insert", (0, plugin_parent_str))?;
            }

            let path_list: Vec<String> = path.extract()?;
            info!("sys.path after modifications: {:?}", path_list);

            let star_mod = py.import("astrbot.core.star.star")?;
            let star_registry = star_mod.getattr("star_registry")?;
            let star_map = star_mod.getattr("star_map")?;

            let before_count: usize = star_registry.call_method0("__len__")?.extract()?;

            let plugin_dir_name = info.dir.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("main");
            let module_name = format!("{}.main", plugin_dir_name);
            let py_module = match py.import(&module_name) {
                Ok(m) => Some(m),
                Err(e) => {
                    let importlib = py.import("importlib")?;
                    match importlib.call_method1("reload", (py.import(&module_name)?,)) {
                        Ok(m) => m.cast_into::<PyModule>().ok(),
                        Err(_) => {
                            anyhow::bail!("导入插件模块失败: {}", e);
                        }
                    }
                }
            };
            let _py_module = py_module;

            let after_count: usize = star_registry.call_method0("__len__")?.extract()?;
            info!(
                "插件 {} 注册了 {} 个 Star 类",
                info.name,
                after_count.saturating_sub(before_count)
            );

            let commands = self.collect_commands(py, &star_map, &info.name)?;

            let commands: Vec<_> = commands
                .into_iter()
                .filter(|cmd| {
                    if command_registry.has_command(&cmd.name) {
                        warn!(
                            "插件命令 '{}' 与核心命令冲突，已跳过注册",
                            cmd.name
                        );
                        return false;
                    }
                    for alias in &cmd.aliases {
                        if command_registry.has_command(alias) {
                            warn!(
                                "插件命令别名 '{}' 与核心命令冲突，已跳过注册命令 '{}'",
                                alias, cmd.name
                            );
                            return false;
                        }
                    }
                    info!(
                        "注册插件命令: {} (别名: {:?}) - {}",
                        cmd.name, cmd.aliases, cmd.desc
                    );
                    true
                })
                .collect();

            let plugin = LoadedPlugin {
                name: info.name.clone(),
                module_path: module_name.to_string(),
                metadata: info.metadata.clone(),
                plugin_dir: info.dir.clone(),
                commands: commands.clone(),
            };

            Ok(plugin)
        })
    }

    fn collect_commands(
        &self,
        py: Python<'_>,
        star_map: &Bound<'_, PyAny>,
        plugin_name: &str,
    ) -> Result<Vec<PythonCommandEntry>> {
        let mut commands = Vec::new();

        let items: Vec<(String, _)> = star_map
            .call_method0("items")?
            .try_iter()?
            .filter_map(|item| {
                let item = item.ok()?;
                let key: String = item.get_item(0).ok()?.extract().ok()?;
                Some((key, item))
            })
            .collect();

        let expected_module = format!("{}.main", plugin_name);
        for (_module_path, _item) in items {
            let handler_registry = py.import("astrbot.core.star.star_handler")?;
            let registry = handler_registry.getattr("star_handlers_registry")?;

            let handlers = registry.call_method0("__iter__")?;
            for handler in handlers.try_iter()?.flatten() {
                let handler_module: String = handler
                    .getattr("handler_module_path")
                    .ok()
                    .and_then(|v| v.extract().ok())
                    .unwrap_or_default();

                if handler_module == expected_module || handler_module == "main" {
                    let handler_name: String = handler
                        .getattr("handler_name")
                        .ok()
                        .and_then(|v| v.extract().ok())
                        .unwrap_or_default();
                    let full_name: String = handler
                        .getattr("handler_full_name")
                        .ok()
                        .and_then(|v| v.extract().ok())
                        .unwrap_or_default();
                    let desc: String = handler
                        .getattr("desc")
                        .ok()
                        .and_then(|v| v.extract().ok())
                        .unwrap_or_default();

                    let filters = handler.getattr("event_filters")?;
                    for f in filters.try_iter()?.flatten() {
                        let filter_type: String = f
                            .get_type()
                            .name()
                            .ok()
                            .and_then(|n| n.extract().ok())
                            .unwrap_or_default();
                        if filter_type == "CommandFilter" {
                            let cmd_name: String = f
                                .getattr("command_name")
                                .ok()
                                .and_then(|v| v.extract().ok())
                                .unwrap_or(handler_name.clone());
                            let aliases: Vec<String> = f
                                .getattr("alias")
                                .ok()
                                .and_then(|v| {
                                    v.try_iter()
                                        .ok()?
                                        .filter_map(|a| a.ok()?.extract().ok())
                                        .collect::<Vec<_>>()
                                        .into()
                                })
                                .unwrap_or_default();

                            commands.push(PythonCommandEntry {
                                name: cmd_name,
                                aliases,
                                handler_full_name: full_name.clone(),
                                desc: desc.clone(),
                            });
                        }
                    }
                }
            }
        }

        Ok(commands)
    }

    pub async fn dispatch_command(
        &self,
        cmd_name: &str,
        args: &[&str],
        event_ctx: &EventContext,
    ) -> Result<bool> {
        let handler_info = {
            let plugins = self.loaded_plugins.read().expect("failed to read plugins");
            plugins.iter()
                .find_map(|(_name, plugin)| {
                    plugin.commands.iter()
                        .find(|cmd| cmd.name == cmd_name || cmd.aliases.iter().any(|a| a == cmd_name))
                        .map(|cmd| cmd.handler_full_name.clone())
                })
        };

        if let Some(handler_full_name) = handler_info {
            return self.execute_handler(&handler_full_name, args, event_ctx).await;
        }

        Ok(false)
    }

    pub async fn execute_handler(
        &self,
        handler_full_name: &str,
        args: &[&str],
        event_ctx: &EventContext,
    ) -> Result<bool> {
        let result = self.execute_python_handler(handler_full_name, args, event_ctx).await?;
        
        if let Some(text) = result {
            if !text.is_empty() {
                event_ctx.send_message(&text).await;
            }
            return Ok(true);
        }
        Ok(false)
    }

    async fn execute_python_handler(
        &self,
        handler_full_name: &str,
        _args: &[&str],
        event_ctx: &EventContext,
    ) -> Result<Option<String>> {
        let admin_ids = self.admin_ids.clone();
        let handler_name = handler_full_name.to_string();
        let message_str = event_ctx.msg().raw_message.clone();
        let sender_id = event_ctx.msg().sender.user_id.to_string();
        let group_id = if event_ctx.msg().group_id != 0 {
            event_ctx.msg().group_id.to_string()
        } else {
            String::new()
        };
        let self_id = event_ctx.msg().self_id.to_string();
        let is_admin = admin_ids.contains(&sender_id);
        let sender_name = event_ctx.msg().sender.nickname.clone();
        let is_group = event_ctx.msg().group_id != 0;
        let venv_path = self.venv_path.clone();
        let stub_path = self.stub_path.clone();

        let result = tokio::task::spawn_blocking(move || {
            Python::attach(|py| {
                let sys = py.import("sys")?;
                let path = sys.getattr("path")?;
                
                let site_packages = super::venv::get_site_packages(&venv_path)
                    .unwrap_or_else(|_| venv_path.join("Lib").join("site-packages"));
                let site_packages_str = site_packages.to_string_lossy().to_string();
                if !path.contains(&site_packages_str)? {
                    path.call_method1("insert", (0, &site_packages_str))?;
                }

                let stub_abs = if stub_path.is_absolute() {
                    stub_path.clone()
                } else {
                    std::env::current_dir().unwrap_or_default().join(&stub_path)
                };
                let stub_str = stub_abs.to_string_lossy().to_string();
                if !path.contains(&stub_str)? {
                    path.call_method1("insert", (0, &stub_str))?;
                }

                let mut py_event = PyAstrMessageEvent::new(
                    message_str,
                    sender_id,
                    sender_name,
                    group_id,
                    self_id,
                    is_admin,
                );
                py_event.is_group = is_group;

                let handler_registry = py.import("astrbot.core.star.star_handler")?;
                let registry = handler_registry.getattr("star_handlers_registry")?;
                let handler_md = registry.call_method1(
                    "get_handler_by_full_name",
                    (&handler_name,),
                )?;

                if handler_md.is_none() {
                    return Ok::<Option<String>, anyhow::Error>(None);
                }

                let handler_module_path: String = handler_md
                    .getattr("handler_module_path")?
                    .extract()?;

                let star_mod = py.import("astrbot.core.star.star")?;
                let star_map = star_mod.getattr("star_map")?;
                let star_metadata = star_map.get_item(&handler_module_path)?;

                if star_metadata.is_none() {
                    return Ok::<Option<String>, anyhow::Error>(None);
                }

                let py_event_obj = Py::new(py, py_event)?;
                
                let executor = py.import("astrbot.core.star.star_handler")?;
                let context_mod = py.import("astrbot.api.star")?;
                let context_cls = context_mod.getattr("Context")?;
                
                let star_metadata_dict: Bound<'_, pyo3::types::PyDict> = star_metadata
                    .extract()
                    .map_err(|e| anyhow::anyhow!("Failed to extract star_metadata as dict: {}", e))?;
                
                let execute_fn = executor.getattr("execute_handler_async")?;
                let result = execute_fn.call1((star_metadata_dict, handler_md, py_event_obj.clone_ref(py), context_cls));
                
                match result {
                    Ok(_) => {
                        let event_ref = py_event_obj.borrow(py);
                        let text = event_ref.take_result_text();
                        if event_ref.is_result_stopped() {
                            return Ok(Some(text.unwrap_or_default()));
                        }
                        Ok(text)
                    }
                    Err(e) => {
                        error!("Python handler 执行失败: {}", e);
                        Ok(None)
                    }
                }
            })
        })
        .await??;

        Ok(result)
    }

    #[allow(dead_code)]
    pub fn admin_ids(&self) -> &[String] {
        &self.admin_ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tokio::runtime::Runtime;

    fn get_test_paths() -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let project_root = std::env::current_dir()
            .expect("failed to get current dir")
            .canonicalize()
            .expect("failed to canonicalize");
        let data_dir = project_root.join("data").join("tests").join("python_plugin");
        let plugins_dir = data_dir.join("plugins");
        let venv_dir = data_dir.join("python-venv");
        let stub_path = project_root.join("packages").join("astrbot_pyo3_interface");
        (project_root, plugins_dir, venv_dir, stub_path)
    }

    fn setup_test_plugin(plugins_dir: &Path) {
        let hello_dir = plugins_dir.join("hello");
        std::fs::create_dir_all(&hello_dir).expect("failed to create hello dir");
        let main_py = hello_dir.join("main.py");
        let metadata = hello_dir.join("metadata.json");
        
        let plugin_code = r#"
from astrbot.api import star
from astrbot.api.event import AstrMessageEvent, filter, MessageEventResult

class Main(star.Star):
    name = "hello"
    author = "Test"
    
    @filter.command("hello", desc="Say hello")
    async def hello(self, event: AstrMessageEvent):
        event.set_result(MessageEventResult().message("Hello from Python plugin!"))
    
    @filter.command("echo", desc="Echo back")
    async def echo(self, event: AstrMessageEvent):
        message = event.get_message_str()
        if " " in message:
            echo_text = message.split(" ", 1)[1]
        else:
            echo_text = "No message"
        event.set_result(event.plain_result(f"Echo: {echo_text}"))
"#;
        std::fs::write(&main_py, plugin_code).expect("failed to write main.py");
        
        let metadata_json = r#"{"name": "hello", "version": "1.0.0"}"#;
        std::fs::write(&metadata, metadata_json).expect("failed to write metadata.json");
    }

    fn cleanup_test_env(venv_dir: &Path, plugins_dir: &Path) {
        let _ = std::fs::remove_dir_all(venv_dir);
        let _ = std::fs::remove_dir_all(plugins_dir);
    }

    #[test]
    fn test_plugin_init_and_load() {
        let (project_root, plugins_dir, venv_dir, stub_path) = get_test_paths();
        
        cleanup_test_env(&venv_dir, &plugins_dir);
        setup_test_plugin(&plugins_dir);
        
        let command_registry = CommandRegistry::new(vec![]);
        let manager = PythonPluginManager::new(
            venv_dir.clone(),
            plugins_dir.clone(),
            stub_path,
            vec![],
        );
        
        let result = manager.init(&project_root);
        assert!(result.is_ok(), "init failed: {:?}", result.err());
        
        let loaded = manager.load_all_plugins(&command_registry);
        assert!(loaded.is_ok(), "load_all_plugins failed: {:?}", loaded.err());
        let loaded_names = loaded.unwrap();
        assert!(loaded_names.contains(&"hello".to_string()));
        
        cleanup_test_env(&venv_dir, &plugins_dir);
    }

    #[test]
    fn test_execute_hello_command() {
        let (project_root, plugins_dir, venv_dir, stub_path) = get_test_paths();
        
        cleanup_test_env(&venv_dir, &plugins_dir);
        setup_test_plugin(&plugins_dir);
        
        let command_registry = CommandRegistry::new(vec![]);
        let manager = PythonPluginManager::new(
            venv_dir.clone(),
            plugins_dir.clone(),
            stub_path,
            vec![],
        );
        
        manager.init(&project_root).expect("init failed");
        manager.load_all_plugins(&command_registry).expect("load failed");
        
        let rt = Runtime::new().expect("failed to create runtime");
        
        struct MockEventContext {
            raw_message: String,
            sender_id: i64,
            group_id: i64,
            self_id: i64,
            sender_name: String,
        }
        
        impl MockEventContext {
            fn msg(&self) -> MockMessage {
                MockMessage {
                    raw_message: self.raw_message.clone(),
                    sender: MockSender {
                        user_id: self.sender_id,
                        nickname: self.sender_name.clone(),
                    },
                    group_id: self.group_id,
                    self_id: self.self_id,
                }
            }
        }
        
        struct MockMessage {
            raw_message: String,
            sender: MockSender,
            group_id: i64,
            self_id: i64,
        }
        
        struct MockSender {
            user_id: i64,
            nickname: String,
        }
        
        let mock_ctx = MockEventContext {
            raw_message: "hello".to_string(),
            sender_id: 12345,
            group_id: 0,
            self_id: 99999,
            sender_name: "TestUser".to_string(),
        };

        let handler_info = {
            let plugins = manager.loaded_plugins.read().expect("failed to read plugins");
            plugins.iter()
                .find_map(|(_name, plugin)| {
                    plugin.commands.iter()
                        .find(|cmd| cmd.name == "hello")
                        .map(|cmd| cmd.handler_full_name.clone())
                })
        };
        
        assert!(handler_info.is_some(), "hello handler not found");
        
        let handler_full_name = handler_info.unwrap();
        
        let result_text: Option<String> = rt.block_on(async {
            let handler_name = handler_full_name.clone();
            let message_str = mock_ctx.msg().raw_message.clone();
            let sender_id = mock_ctx.msg().sender.user_id.to_string();
            let group_id = if mock_ctx.msg().group_id != 0 {
                mock_ctx.msg().group_id.to_string()
            } else {
                String::new()
            };
            let self_id = mock_ctx.msg().self_id.to_string();
            let sender_name = mock_ctx.msg().sender.nickname.clone();
            let is_admin = false;
            let is_group = mock_ctx.msg().group_id != 0;

            tokio::task::spawn_blocking(move || {
                Python::attach(|py| {
                    let mut py_event = PyAstrMessageEvent::new(
                        message_str,
                        sender_id,
                        sender_name,
                        group_id,
                        self_id,
                        is_admin,
                    );
                    py_event.is_group = is_group;

                    let handler_registry = py.import("astrbot.core.star.star_handler")?;
                    let registry = handler_registry.getattr("star_handlers_registry")?;
                    let handler_md = registry.call_method1(
                        "get_handler_by_full_name",
                        (&handler_name,),
                    )?;

                    if handler_md.is_none() {
                        return Ok::<Option<String>, anyhow::Error>(None);
                    }

                    let handler_module_path: String = handler_md
                        .getattr("handler_module_path")?
                        .extract()?;

                    let star_mod = py.import("astrbot.core.star.star")?;
                    let star_map = star_mod.getattr("star_map")?;
                    let star_metadata = star_map.get_item(&handler_module_path)?;

                    let star_instance = if star_metadata.is_none() {
                        return Ok::<Option<String>, anyhow::Error>(None);
                    } else {
                        let star_cls_attr = star_metadata.getattr("star_cls")?;
                        if star_cls_attr.is_none() {
                            let star_cls_type = star_metadata.getattr("star_cls_type")?;
                            if star_cls_type.is_none() {
                                anyhow::bail!("Star class type not found for module: {}", handler_module_path);
                            }
                            
                            let context_mod = py.import("astrbot.api.star")?;
                            let context_cls = context_mod.getattr("Context")?;
                            let context = context_cls.call0()?;
                            
                            let config: Bound<'_, pyo3::types::PyDict> = star_metadata
                                .getattr("config")?
                                .extract()
                                .unwrap_or_else(|_| pyo3::types::PyDict::new(py));
                            
                            let instance = star_cls_type.call1((&context, &config))?;
                            star_metadata.setattr("star_cls", &instance)?;
                            instance
                        } else {
                            star_cls_attr
                        }
                    };

                    let handler_fn = handler_md.getattr("handler")?;

                    let py_event_obj = Py::new(py, py_event)?;
                    let coroutine = handler_fn.call1((star_instance, py_event_obj.clone_ref(py)))?;

                    let asyncio = py.import("asyncio")?;
                    let new_loop = asyncio.call_method0("new_event_loop")?;
                    asyncio.call_method1("set_event_loop", (&new_loop,))?;
                    let result = new_loop.call_method1("run_until_complete", (coroutine,));

                    match result {
                        Ok(_) => {
                            let event_ref = py_event_obj.borrow(py);
                            let text = event_ref.take_result_text();
                            if event_ref.is_result_stopped() {
                                return Ok(Some(text.unwrap_or_default()));
                            }
                            Ok(text)
                        }
                        Err(e) => {
                            eprintln!("Python handler execution failed: {}", e);
                            Ok(None)
                        }
                    }
                })
            })
            .await
            .expect("spawn_blocking failed")
            .expect("Python execution failed")
        });
        
        assert!(result_text.is_some(), "No result text returned");
        let text = result_text.unwrap();
        assert!(text.contains("Hello from Python plugin"), "Unexpected result: {}", text);
        
        cleanup_test_env(&venv_dir, &plugins_dir);
    }

    #[test]
    fn test_execute_echo_command() {
        let (project_root, plugins_dir, venv_dir, stub_path) = get_test_paths();
        
        cleanup_test_env(&venv_dir, &plugins_dir);
        setup_test_plugin(&plugins_dir);
        
        let command_registry = CommandRegistry::new(vec![]);
        let manager = PythonPluginManager::new(
            venv_dir.clone(),
            plugins_dir.clone(),
            stub_path,
            vec![],
        );
        
        manager.init(&project_root).expect("init failed");
        manager.load_all_plugins(&command_registry).expect("load failed");
        
        let rt = Runtime::new().expect("failed to create runtime");
        
        let handler_info = {
            let plugins = manager.loaded_plugins.read().expect("failed to read plugins");
            plugins.iter()
                .find_map(|(_name, plugin)| {
                    plugin.commands.iter()
                        .find(|cmd| cmd.name == "echo")
                        .map(|cmd| cmd.handler_full_name.clone())
                })
        };
        
        assert!(handler_info.is_some(), "echo handler not found");
        
        let handler_full_name = handler_info.unwrap();
        
        let result_text: Option<String> = rt.block_on(async {
            let handler_name = handler_full_name.clone();
            let message_str = "echo test message here".to_string();
            let sender_id = "12345".to_string();
            let group_id = String::new();
            let self_id = "99999".to_string();
            let sender_name = "TestUser".to_string();
            let is_admin = false;
            let is_group = false;

            tokio::task::spawn_blocking(move || {
                Python::attach(|py| {
                    let mut py_event = PyAstrMessageEvent::new(
                        message_str,
                        sender_id,
                        sender_name,
                        group_id,
                        self_id,
                        is_admin,
                    );
                    py_event.is_group = is_group;

                    let handler_registry = py.import("astrbot.core.star.star_handler")?;
                    let registry = handler_registry.getattr("star_handlers_registry")?;
                    let handler_md = registry.call_method1(
                        "get_handler_by_full_name",
                        (&handler_name,),
                    )?;

                    if handler_md.is_none() {
                        return Ok::<Option<String>, anyhow::Error>(None);
                    }

                    let handler_module_path: String = handler_md
                        .getattr("handler_module_path")?
                        .extract()?;

                    let star_mod = py.import("astrbot.core.star.star")?;
                    let star_map = star_mod.getattr("star_map")?;
                    let star_metadata = star_map.get_item(&handler_module_path)?;

                    let star_instance = if star_metadata.is_none() {
                        return Ok::<Option<String>, anyhow::Error>(None);
                    } else {
                        let star_cls_attr = star_metadata.getattr("star_cls")?;
                        if star_cls_attr.is_none() {
                            let star_cls_type = star_metadata.getattr("star_cls_type")?;
                            if star_cls_type.is_none() {
                                anyhow::bail!("Star class type not found for module: {}", handler_module_path);
                            }
                            
                            let context_mod = py.import("astrbot.api.star")?;
                            let context_cls = context_mod.getattr("Context")?;
                            let context = context_cls.call0()?;
                            
                            let config: Bound<'_, pyo3::types::PyDict> = star_metadata
                                .getattr("config")?
                                .extract()
                                .unwrap_or_else(|_| pyo3::types::PyDict::new(py));
                            
                            let instance = star_cls_type.call1((&context, &config))?;
                            star_metadata.setattr("star_cls", &instance)?;
                            instance
                        } else {
                            star_cls_attr
                        }
                    };

                    let handler_fn = handler_md.getattr("handler")?;

                    let py_event_obj = Py::new(py, py_event)?;
                    let coroutine = handler_fn.call1((star_instance, py_event_obj.clone_ref(py)))?;

                    let asyncio = py.import("asyncio")?;
                    let new_loop = asyncio.call_method0("new_event_loop")?;
                    asyncio.call_method1("set_event_loop", (&new_loop,))?;
                    let result = new_loop.call_method1("run_until_complete", (coroutine,));

                    match result {
                        Ok(_) => {
                            let event_ref = py_event_obj.borrow(py);
                            let text = event_ref.take_result_text();
                            if event_ref.is_result_stopped() {
                                return Ok(Some(text.unwrap_or_default()));
                            }
                            Ok(text)
                        }
                        Err(e) => {
                            eprintln!("Python handler execution failed: {}", e);
                            Ok(None)
                        }
                    }
                })
            })
            .await
            .expect("spawn_blocking failed")
            .expect("Python execution failed")
        });
        
        assert!(result_text.is_some(), "No result text returned");
        let text = result_text.unwrap();
        assert!(text.contains("Echo: test message here"), "Unexpected result: {}", text);
        
        cleanup_test_env(&venv_dir, &plugins_dir);
    }
}
