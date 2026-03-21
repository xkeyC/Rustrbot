pub mod hooks;
pub mod loader;
pub mod manager;
pub mod py_event;
pub mod venv;

pub use manager::PythonPluginManager;

use std::path::Path;
use std::sync::Arc;
use anyhow::Result;
use tracing::info;

use crate::bot::command::CommandRegistry;

pub fn create_python_plugin_system(
    project_root: &Path,
    data_dir: &Path,
    admin_ids: Vec<String>,
    command_registry: &CommandRegistry,
) -> Result<Arc<PythonPluginManager>> {
    let plugins_dir = data_dir.join("plugins");
    let venv_dir = data_dir.join("python-venv");
    let stub_path = project_root.join("packages").join("astrbot_pyo3_interface");

    let manager = PythonPluginManager::new(
        venv_dir,
        plugins_dir,
        stub_path,
        admin_ids,
    );

    manager.init(project_root)?;
    let loaded = manager.load_all_plugins(command_registry)?;
    info!("Python 插件系统就绪，已加载: {:?}", loaded);

    Ok(Arc::new(manager))
}
