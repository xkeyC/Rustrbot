use anyhow::{Context as AnyhowContext, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::{info, warn};

/// 检查 uv 是否可用
pub fn is_uv_available() -> bool {
    Command::new("uv")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// 尝试使用系统 Python 创建 venv（降级方案）
pub fn ensure_venv_with_system_python(venv_path: &Path) -> Result<PathBuf> {
    let python_exe = get_python_executable(venv_path);

    if python_exe.exists() {
        info!("Python venv 已存在: {:?}", venv_path);
        return Ok(python_exe);
    }

    info!("使用系统 Python 创建虚拟环境: {:?}", venv_path);

    // 尝试 python3 或 python
    let python_cmd = if Command::new("python3").arg("--version").output().is_ok() {
        "python3"
    } else {
        "python"
    };

    let status = Command::new(python_cmd)
        .args(["-m", "venv"])
        .arg(venv_path)
        .status()
        .context("使用系统 Python 创建 venv 失败")?;

    if !status.success() {
        anyhow::bail!("系统 Python venv 创建失败，退出码: {:?}", status.code());
    }

    info!("Python 虚拟环境创建成功: {:?}", venv_path);
    Ok(python_exe)
}

/// 确保 Python 虚拟环境存在
pub fn ensure_venv(venv_path: &Path, _project_root: &Path) -> Result<PathBuf> {
    let python_exe = get_python_executable(venv_path);

    if python_exe.exists() {
        info!("Python venv 已存在: {:?}", venv_path);
        return Ok(python_exe);
    }

    // 检查 uv 是否可用
    if is_uv_available() {
        info!("使用 uv 创建 Python 虚拟环境: {:?}", venv_path);

        // 使用绝对路径
        let venv_abs = std::fs::canonicalize(".")
            .unwrap_or_else(|_| std::env::current_dir().unwrap())
            .join(venv_path);

        let output = Command::new("uv")
            .args(["venv", "--python", "3.12"])
            .arg(&venv_abs)
            .output();

        match output {
            Ok(output) => {
                if output.status.success() {
                    info!("Python 虚拟环境创建成功: {:?}", venv_path);
                    Ok(python_exe)
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    warn!("uv venv 创建失败: {}", stderr);
                    warn!("尝试使用系统 Python...");
                    ensure_venv_with_system_python(venv_path)
                }
            }
            Err(e) => {
                warn!("执行 uv 命令失败: {}，尝试使用系统 Python...", e);
                ensure_venv_with_system_python(venv_path)
            }
        }
    } else {
        warn!("uv 不可用，使用系统 Python 创建虚拟环境");
        ensure_venv_with_system_python(venv_path)
    }
}

/// 安装依赖
pub fn install_deps(
    venv_path: &Path,
    requirements_path: &Path,
    _project_root: &Path,
) -> Result<()> {
    if !requirements_path.exists() {
        info!("无 requirements.txt，跳过依赖安装");
        return Ok(());
    }

    info!("安装 Python 依赖: {:?}", requirements_path);

    let python = get_python_executable(venv_path);

    // 优先使用 venv 中的 pip
    let status = if is_uv_available() {
        Command::new("uv")
            .args(["pip", "install", "-r"])
            .arg(requirements_path)
            .args(["--python", &python.to_string_lossy()])
            .status()
    } else {
        Command::new(&python)
            .args(["-m", "pip", "install", "-r"])
            .arg(requirements_path)
            .status()
    }
    .context("执行 pip install 失败")?;

    if !status.success() {
        warn!("pip install 返回非零退出码: {:?}", status.code());
    }

    Ok(())
}

/// 安装 astrbot_pyo3_interface stub 包到 venv
pub fn install_stub_package(
    venv_path: &Path,
    stub_path: &Path,
    _project_root: &Path,
) -> Result<()> {
    info!("安装 astrbot_pyo3_interface stub 包: {:?}", stub_path);

    let python = get_python_executable(venv_path);

    // 优先使用 venv 中的 pip
    let status = if is_uv_available() {
        Command::new("uv")
            .args(["pip", "install", "-e"])
            .arg(stub_path)
            .args(["--python", &python.to_string_lossy()])
            .status()
    } else {
        Command::new(&python)
            .args(["-m", "pip", "install", "-e"])
            .arg(stub_path)
            .status()
    }
    .context("执行 pip install stub 包失败")?;

    if !status.success() {
        warn!("安装 stub 包返回非零退出码: {:?}", status.code());
    }

    Ok(())
}

/// 获取 venv 中的 Python 可执行文件路径
pub fn get_python_executable(venv_path: &Path) -> PathBuf {
    if cfg!(target_os = "windows") {
        venv_path.join("Scripts").join("python.exe")
    } else {
        venv_path.join("bin").join("python")
    }
}

/// 获取 venv 的 site-packages 路径
pub fn get_site_packages(venv_path: &Path) -> Result<PathBuf> {
    let python = get_python_executable(venv_path);
    let output = Command::new(&python)
        .args(["-c", "import site; print(site.getsitepackages()[0])"])
        .output()
        .context("获取 site-packages 路径失败")?;

    if !output.status.success() {
        anyhow::bail!("获取 site-packages 路径失败");
    }

    let path_str = String::from_utf8(output.stdout).context("site-packages 路径包含无效 UTF-8")?;
    Ok(PathBuf::from(path_str.trim()))
}

pub fn setup_python_path(venv_path: &Path, stub_path: &Path) -> Result<()> {
    let site_packages = get_site_packages(venv_path)?;

    // 获取 stub_path 的绝对路径
    let stub_abs = if stub_path.is_absolute() {
        stub_path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(stub_path)
    };

    // PYTHONPATH 使用系统路径分隔符（Windows: ; Unix: :）
    let pythonpath = if cfg!(target_os = "windows") {
        format!("{};{}", stub_abs.display(), site_packages.display())
    } else {
        format!("{}:{}", stub_abs.display(), site_packages.display())
    };

    unsafe {
        std::env::set_var("PYTHONPATH", &pythonpath);
    }
    info!("设置 PYTHONPATH: {}", pythonpath);

    Ok(())
}

/// 初始化完整的 Python 环境
pub fn init_python_env(
    venv_path: &Path,
    plugins_dir: &Path,
    stub_path: &Path,
    project_root: &Path,
) -> Result<PathBuf> {
    let python_exe = ensure_venv(venv_path, project_root)?;

    // 安装 stub 包
    install_stub_package(venv_path, stub_path, project_root)?;

    // 扫描所有插件的 requirements.txt 并安装
    if plugins_dir.exists() {
        for entry in std::fs::read_dir(plugins_dir)? {
            let entry = entry?;
            let req_file = entry.path().join("requirements.txt");
            if req_file.exists()
                && let Err(e) = install_deps(venv_path, &req_file, project_root)
            {
                warn!("安装插件依赖失败 {:?}: {}", entry.path(), e);
            }
        }
    }

    // 设置 PYTHONPATH
    setup_python_path(venv_path, stub_path)?;

    Ok(python_exe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn test_dir() -> PathBuf {
        PathBuf::from("data/tests/venv_test")
    }

    fn cleanup_test_dir() {
        let dir = test_dir();
        if dir.exists() {
            fs::remove_dir_all(&dir).ok();
        }
    }

    #[test]
    fn test_get_python_executable_windows() {
        let venv_path = Path::new("data/tests/venv");
        #[cfg(target_os = "windows")]
        {
            let python = get_python_executable(venv_path);
            assert!(python.ends_with("data/tests/venv/Scripts/python.exe"));
        }
    }

    #[test]
    fn test_get_python_executable_unix() {
        #[cfg(not(target_os = "windows"))]
        {
            let venv_path = Path::new("data/tests/venv");
            let python = get_python_executable(venv_path);
            assert!(python.ends_with("data/tests/venv/bin/python"));
        }
    }

    #[test]
    fn test_venv_path_construction() {
        let base = Path::new("data/tests");
        let venv = base.join("python-venv");
        assert!(venv.ends_with("python-venv"));
    }

    #[test]
    fn test_stub_path_construction() {
        let project_root = Path::new(".");
        let stub_path = project_root.join("packages").join("astrbot_pyo3_interface");
        assert!(stub_path.ends_with("astrbot_pyo3_interface"));
    }

    #[test]
    fn test_is_uv_available() {
        // 这个测试只是验证函数不会 panic
        // 结果取决于系统是否安装了 uv
        let available = is_uv_available();
        println!("uv available: {}", available);
        // 不断言具体值，因为系统环境不同
    }

    /// 集成测试：真正创建 venv
    #[test]
    fn test_ensure_venv_real() {
        cleanup_test_dir();
        let venv_path = test_dir().join("test_venv");
        let project_root = Path::new(".");

        // 如果已存在，先删除
        if venv_path.exists() {
            fs::remove_dir_all(&venv_path).ok();
        }

        let result = ensure_venv(&venv_path, project_root);

        // 必须成功创建（系统有 Python）
        assert!(result.is_ok(), "venv 创建应该成功: {:?}", result.err());
        let python_exe = result.unwrap();
        assert!(python_exe.exists(), "Python 可执行文件应该存在");

        // 验证 Python 可以运行
        let output = Command::new(&python_exe)
            .args(["-c", "print('hello')"])
            .output()
            .expect("应该能运行 Python");
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("hello"));

        // 清理
        if venv_path.exists() {
            fs::remove_dir_all(&venv_path).ok();
        }
    }

    /// 测试：如果 venv 已存在，应该直接返回
    #[test]
    fn test_ensure_venv_already_exists() {
        cleanup_test_dir();
        let venv_path = test_dir().join("existing_venv");
        let python_exe_path = get_python_executable(&venv_path);

        // 创建假的 venv 结构
        fs::create_dir_all(python_exe_path.parent().unwrap()).unwrap();
        fs::write(&python_exe_path, "fake python").unwrap();

        let result = ensure_venv(&venv_path, Path::new("."));
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), python_exe_path);

        // 清理
        fs::remove_dir_all(&venv_path).ok();
    }

    #[test]
    fn test_site_packages_parsing() {
        // 这个测试验证 site-packages 路径解析逻辑
        // 实际获取需要真实 venv，所以只测试路径格式
        let venv_path = Path::new("data/tests/venv");
        let python_exe = get_python_executable(venv_path);

        // 在 Windows 上应该是 Scripts/python.exe
        #[cfg(target_os = "windows")]
        assert!(python_exe.to_string_lossy().contains("Scripts"));

        // 在 Unix 上应该是 bin/python
        #[cfg(not(target_os = "windows"))]
        assert!(python_exe.to_string_lossy().contains("bin/python"));
    }
}
