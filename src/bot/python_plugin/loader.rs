use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Deserialize;
use tracing::{info, warn};

#[derive(Debug, Clone, Deserialize)]
pub struct PluginMetadata {
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub desc: String,
    #[serde(default = "default_version")]
    pub version: String,
}

fn default_version() -> String {
    "0.0.0".to_string()
}

/// 已加载的插件信息
#[derive(Clone)]
pub struct LoadedPlugin {
    pub name: String,
    #[allow(dead_code)]
    pub module_path: String,
    #[allow(dead_code)]
    pub metadata: PluginMetadata,
    #[allow(dead_code)]
    pub plugin_dir: PathBuf,
    pub commands: Vec<PythonCommandEntry>,
}

/// Python 命令条目
#[derive(Clone)]
pub struct PythonCommandEntry {
    pub name: String,
    pub aliases: Vec<String>,
    pub handler_full_name: String,
    pub desc: String,
}

/// 发现 plugins 目录下的所有插件
pub fn discover_plugins(plugins_dir: &Path) -> Result<Vec<PluginInfo>> {
    let mut plugins = Vec::new();

    if !plugins_dir.exists() {
        warn!("插件目录不存在: {:?}", plugins_dir);
        return Ok(plugins);
    }

    for entry in std::fs::read_dir(plugins_dir)? {
        let entry = entry?;
        let path = entry.path();

        if !path.is_dir() {
            continue;
        }

        let main_py = path.join("main.py");
        if !main_py.exists() {
            continue;
        }

        let metadata = load_metadata(&path);
        let plugin_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        plugins.push(PluginInfo {
            name: plugin_name,
            dir: path.clone(),
            main_py,
            metadata,
        });

        info!("发现插件: {:?}", path);
    }

    info!("共发现 {} 个插件", plugins.len());
    Ok(plugins)
}

/// 插件发现信息
#[derive(Debug, Clone)]
pub struct PluginInfo {
    pub name: String,
    pub dir: PathBuf,
    pub main_py: PathBuf,
    pub metadata: PluginMetadata,
}

/// 从 metadata.yaml 加载插件元数据
fn load_metadata(plugin_dir: &Path) -> PluginMetadata {
    let metadata_path = plugin_dir.join("metadata.yaml");

    if !metadata_path.exists() {
        let dir_name = plugin_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        return PluginMetadata {
            name: dir_name.clone(),
            author: String::new(),
            desc: String::new(),
            version: "0.0.0".to_string(),
        };
    }

    match std::fs::read_to_string(&metadata_path) {
        Ok(content) => match serde_yaml::from_str::<PluginMetadata>(&content) {
            Ok(md) => md,
            Err(e) => {
                warn!("解析 metadata.yaml 失败 {:?}: {}", metadata_path, e);
                let dir_name = plugin_dir
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                PluginMetadata {
                    name: dir_name,
                    author: String::new(),
                    desc: String::new(),
                    version: "0.0.0".to_string(),
                }
            }
        },
        Err(e) => {
            warn!("读取 metadata.yaml 失败 {:?}: {}", metadata_path, e);
            let dir_name = plugin_dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            PluginMetadata {
                name: dir_name,
                author: String::new(),
                desc: String::new(),
                version: "0.0.0".to_string(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io;

    fn test_dir() -> PathBuf {
        PathBuf::from("data/tests/plugins")
    }

    fn setup_test_dir(name: &str) -> PathBuf {
        let dir = test_dir().join(name);
        if dir.exists() {
            fs::remove_dir_all(&dir).ok();
        }
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> io::Result<()> {
        fs::create_dir_all(&dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let ty = entry.file_type()?;
            if ty.is_dir() {
                copy_dir_all(entry.path(), dst.as_ref().join(entry.file_name()))?;
            } else {
                fs::copy(entry.path(), dst.as_ref().join(entry.file_name()))?;
            }
        }
        Ok(())
    }

    fn copy_hello_plugin_to_test_dir(test_name: &str) -> PathBuf {
        let test_dir = setup_test_dir(test_name);
        let hello_src = PathBuf::from("packages/hello_plugin");
        let hello_dst = test_dir.join("hello");
        copy_dir_all(&hello_src, &hello_dst).expect("Failed to copy hello plugin");
        test_dir
    }

    #[test]
    fn test_discover_plugins_empty_dir() {
        let dir = setup_test_dir("empty");
        let plugins = discover_plugins(&dir).unwrap();
        assert!(plugins.is_empty());
    }

    #[test]
    fn test_discover_plugins_no_main_py() {
        let dir = setup_test_dir("no_main");
        fs::create_dir(dir.join("some_plugin")).unwrap();
        let plugins = discover_plugins(&dir).unwrap();
        assert!(plugins.is_empty());
    }

    #[test]
    fn test_discover_plugins_single_plugin() {
        let dir = setup_test_dir("single");
        let plugin_dir = dir.join("hello");
        fs::create_dir(&plugin_dir).unwrap();
        fs::write(plugin_dir.join("main.py"), "print('hello')").unwrap();

        let plugins = discover_plugins(&dir).unwrap();
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].name, "hello");
        assert!(plugins[0].main_py.exists());
    }

    #[test]
    fn test_discover_plugins_multiple() {
        let dir = setup_test_dir("multiple");

        let plugin1 = dir.join("plugin1");
        fs::create_dir(&plugin1).unwrap();
        fs::write(plugin1.join("main.py"), "").unwrap();

        let plugin2 = dir.join("plugin2");
        fs::create_dir(&plugin2).unwrap();
        fs::write(plugin2.join("main.py"), "").unwrap();

        let not_plugin = dir.join("not_a_plugin");
        fs::create_dir(&not_plugin).unwrap();

        let plugins = discover_plugins(&dir).unwrap();
        assert_eq!(plugins.len(), 2);
        let names: Vec<&str> = plugins.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"plugin1"));
        assert!(names.contains(&"plugin2"));
    }

    #[test]
    fn test_load_metadata_missing_file() {
        let dir = setup_test_dir("metadata_missing");
        let plugin_dir = dir.join("test_plugin");
        fs::create_dir(&plugin_dir).unwrap();

        let metadata = load_metadata(&plugin_dir);
        assert_eq!(metadata.name, "test_plugin");
        assert_eq!(metadata.version, "0.0.0");
    }

    #[test]
    fn test_load_metadata_valid_file() {
        let dir = setup_test_dir("metadata_valid");
        let plugin_dir = dir.join("test_plugin");
        fs::create_dir(&plugin_dir).unwrap();
        fs::write(
            plugin_dir.join("metadata.yaml"),
            "name: MyPlugin\nauthor: TestAuthor\ndesc: A test plugin\nversion: 1.0.0",
        )
        .unwrap();

        let metadata = load_metadata(&plugin_dir);
        assert_eq!(metadata.name, "MyPlugin");
        assert_eq!(metadata.author, "TestAuthor");
        assert_eq!(metadata.desc, "A test plugin");
        assert_eq!(metadata.version, "1.0.0");
    }

    #[test]
    fn test_load_metadata_invalid_yaml() {
        let dir = setup_test_dir("metadata_invalid");
        let plugin_dir = dir.join("test_plugin");
        fs::create_dir(&plugin_dir).unwrap();
        fs::write(plugin_dir.join("metadata.yaml"), "invalid: [yaml: content").unwrap();

        let metadata = load_metadata(&plugin_dir);
        assert_eq!(metadata.name, "test_plugin");
        assert_eq!(metadata.version, "0.0.0");
    }

    #[test]
    fn test_plugin_info_fields() {
        let dir = setup_test_dir("plugin_info");
        let plugin_dir = dir.join("my_plugin");
        fs::create_dir(&plugin_dir).unwrap();
        fs::write(plugin_dir.join("main.py"), "# plugin code").unwrap();

        let plugins = discover_plugins(&dir).unwrap();
        let info = &plugins[0];

        assert_eq!(info.name, "my_plugin");
        assert_eq!(info.dir, plugin_dir);
        assert_eq!(info.main_py, plugin_dir.join("main.py"));
    }

    #[test]
    fn test_load_hello_plugin_real() {
        let dir = copy_hello_plugin_to_test_dir("load_hello_real");

        let plugins = discover_plugins(&dir).unwrap();
        assert_eq!(plugins.len(), 1);

        let info = &plugins[0];
        assert_eq!(info.name, "hello");
        assert!(info.main_py.exists());
        assert!(info.dir.join("metadata.yaml").exists());
        assert_eq!(info.metadata.name, "hello");
        assert_eq!(info.metadata.author, "RustrBot Team");
        assert_eq!(info.metadata.version, "1.0.0");
    }
}
