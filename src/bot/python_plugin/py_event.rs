use pyo3::prelude::*;
use std::collections::HashMap;

use crate::bot::event::EventContext;

#[pyclass(from_py_object)]
#[derive(Clone)]
pub struct PyMessageEventResult {
    pub chain: Vec<String>,
    pub stopped: bool,
    pub use_t2i: Option<bool>,
}

#[pymethods]
impl PyMessageEventResult {
    #[new]
    fn new() -> Self {
        Self {
            chain: Vec::new(),
            stopped: false,
            use_t2i: None,
        }
    }

    fn message(&mut self, text: &str) -> PyResult<Py<Self>> {
        self.chain.push(text.to_string());
        Python::attach(|py| Py::new(py, self.clone()))
    }

    fn url_image(&mut self, url: &str) -> PyResult<Py<Self>> {
        self.chain.push(format!("[IMAGE:{}]", url));
        Python::attach(|py| Py::new(py, self.clone()))
    }

    fn use_t2i(&mut self, flag: bool) -> PyResult<Py<Self>> {
        self.use_t2i = Some(flag);
        Python::attach(|py| Py::new(py, self.clone()))
    }

    fn stop_event(&mut self) -> PyResult<Py<Self>> {
        self.stopped = true;
        Python::attach(|py| Py::new(py, self.clone()))
    }

    fn is_stopped(&self) -> bool {
        self.stopped
    }

    fn get_plain_text(&self) -> String {
        self.chain
            .iter()
            .filter(|s| !s.starts_with("[IMAGE:"))
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[pyclass(skip_from_py_object)]
#[derive(Clone)]
pub struct PyAstrMessageEvent {
    message_str: String,
    sender_id: String,
    sender_name: String,
    group_id: String,
    self_id: String,
    pub is_group: bool,
    is_admin: bool,
    result: Option<PyMessageEventResult>,
    extras: HashMap<String, String>,
}

#[pymethods]
impl PyAstrMessageEvent {
    #[new]
    #[pyo3(signature = (message_str, sender_id, sender_name, group_id, self_id, is_admin))]
    fn py_new(
        message_str: String,
        sender_id: String,
        sender_name: String,
        group_id: String,
        self_id: String,
        is_admin: bool,
    ) -> Self {
        Self::new(
            message_str,
            sender_id,
            sender_name,
            group_id,
            self_id,
            is_admin,
        )
    }

    /// 获取消息字符串
    fn get_message_str(&self) -> String {
        self.message_str.clone()
    }

    /// 获取发送者 ID
    fn get_sender_id(&self) -> String {
        self.sender_id.clone()
    }

    /// 获取发送者名称
    fn get_sender_name(&self) -> String {
        self.sender_name.clone()
    }

    /// 获取会话 ID（群组 ID 或私聊用户 ID）
    fn get_session_id(&self) -> String {
        if self.is_group {
            self.group_id.clone()
        } else {
            self.sender_id.clone()
        }
    }

    /// 获取群组 ID
    fn get_group_id(&self) -> String {
        self.group_id.clone()
    }

    /// 获取机器人自身 ID
    fn get_self_id(&self) -> String {
        self.self_id.clone()
    }

    /// 是否是私聊
    fn is_private_chat(&self) -> bool {
        !self.is_group
    }

    /// 是否是管理员
    fn is_admin(&self) -> bool {
        self.is_admin
    }

    /// 设置消息结果
    fn set_result(&mut self, result: Bound<'_, PyAny>) -> PyResult<()> {
        if let Ok(py_result) = result.extract::<PyMessageEventResult>() {
            self.result = Some(py_result);
            return Ok(());
        }

        let mut py_result = PyMessageEventResult::new();

        let chain = result.getattr("chain")?;
        for item in chain.try_iter()? {
            let item = item?;
            let item_type: String = item.getattr("type")?.extract()?;
            match item_type.as_str() {
                "Plain" => {
                    let text: String = item.getattr("text")?.extract()?;
                    py_result.chain.push(text);
                }
                "Image" => {
                    let url: Option<String> =
                        item.getattr("url").ok().and_then(|v| v.extract().ok());
                    let file: Option<String> =
                        item.getattr("file").ok().and_then(|v| v.extract().ok());
                    if let Some(url) = url.filter(|u| !u.is_empty()) {
                        py_result.chain.push(format!("[IMAGE:{}]", url));
                    } else if let Some(file) = file.filter(|f| !f.is_empty()) {
                        py_result.chain.push(format!("[IMAGE:file:{}]", file));
                    }
                }
                _ => {}
            }
        }

        if let Ok(use_t2i) = result.getattr("use_t2i_") {
            if !use_t2i.is_none() {
                py_result.use_t2i = use_t2i.extract()?;
            }
        }

        if let Ok(is_stopped) = result.call_method0("is_stopped") {
            if is_stopped.extract::<bool>()? {
                py_result.stopped = true;
            }
        }

        self.result = Some(py_result);
        Ok(())
    }

    /// 获取消息结果
    fn get_result(&self) -> Option<PyMessageEventResult> {
        self.result.clone()
    }

    /// 终止事件传播
    fn stop_event(&mut self) {
        if let Some(ref mut r) = self.result {
            r.stopped = true;
        } else {
            let mut r = PyMessageEventResult::new();
            r.stopped = true;
            self.result = Some(r);
        }
    }

    /// 继续事件传播
    fn continue_event(&mut self) {
        if let Some(ref mut r) = self.result {
            r.stopped = false;
        }
    }

    /// 是否终止事件传播
    fn is_stopped(&self) -> bool {
        self.result.as_ref().is_some_and(|r| r.stopped)
    }

    /// 创建空结果
    fn make_result(&self) -> PyMessageEventResult {
        PyMessageEventResult::new()
    }

    /// 创建纯文本结果
    fn plain_result(&self, text: &str) -> PyMessageEventResult {
        let mut r = PyMessageEventResult::new();
        r.chain.push(text.to_string());
        r
    }

    /// 创建图片结果
    fn image_result(&self, url: &str) -> PyMessageEventResult {
        let mut r = PyMessageEventResult::new();
        r.chain.push(format!("[IMAGE:{}]", url));
        r
    }

    /// 设置额外信息
    fn set_extra(&mut self, key: String, value: String) {
        self.extras.insert(key, value);
    }

    /// 获取额外信息
    fn get_extra(&self, key: String, default: Option<String>) -> Option<String> {
        self.extras.get(&key).cloned().or(default)
    }

    /// 是否是 At 或唤醒命令
    #[getter]
    fn is_at_or_wake_command(&self) -> bool {
        true
    }
}

impl PyAstrMessageEvent {
    pub fn new(
        message_str: String,
        sender_id: String,
        sender_name: String,
        group_id: String,
        self_id: String,
        is_admin: bool,
    ) -> Self {
        let is_group = !group_id.is_empty() && group_id != "0";
        Self {
            message_str,
            sender_id,
            sender_name,
            group_id,
            self_id,
            is_group,
            is_admin,
            result: None,
            extras: HashMap::new(),
        }
    }

    pub fn from_event_context(event_ctx: &EventContext, admin_ids: &[String]) -> Self {
        let msg = event_ctx.msg();
        let sender_id = msg.sender.user_id.to_string();
        let group_id = if msg.group_id != 0 {
            msg.group_id.to_string()
        } else {
            String::new()
        };
        let is_admin = admin_ids.contains(&sender_id);

        let sender_name = msg.sender.nickname.clone();

        Self {
            message_str: msg.raw_message.clone(),
            sender_id,
            sender_name,
            group_id,
            self_id: msg.self_id.to_string(),
            is_group: msg.group_id != 0,
            is_admin,
            result: None,
            extras: HashMap::new(),
        }
    }

    pub fn take_result_text(&self) -> Option<String> {
        self.result.as_ref().map(|r| {
            r.chain
                .iter()
                .filter(|s| !s.starts_with("[IMAGE:"))
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        })
    }

    pub fn is_result_stopped(&self) -> bool {
        self.result.as_ref().is_some_and(|r| r.stopped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_py_message_event_result_new() {
        let result = PyMessageEventResult::new();
        assert!(result.chain.is_empty());
        assert!(!result.stopped);
        assert!(result.use_t2i.is_none());
    }

    #[test]
    fn test_py_message_event_result_message() {
        let mut result = PyMessageEventResult::new();
        Python::attach(|_py| {
            let _ = result.message("Hello");
            let _ = result.message("World");
            assert_eq!(result.chain, vec!["Hello", "World"]);
        });
    }

    #[test]
    fn test_py_message_event_result_stop_event() {
        let mut result = PyMessageEventResult::new();
        Python::attach(|_py| {
            let _ = result.stop_event();
            assert!(result.is_stopped());
        });
    }

    #[test]
    fn test_py_message_event_result_get_plain_text() {
        let mut result = PyMessageEventResult::new();
        result.chain.push("Hello".to_string());
        result
            .chain
            .push("[IMAGE:http://example.com/img.png]".to_string());
        result.chain.push("World".to_string());
        assert_eq!(result.get_plain_text(), "Hello World");
    }

    #[test]
    fn test_py_astr_message_event_new() {
        let event = PyAstrMessageEvent::new(
            "hello world".to_string(),
            "12345".to_string(),
            "TestUser".to_string(),
            "67890".to_string(),
            "99999".to_string(),
            false,
        );
        assert_eq!(event.get_message_str(), "hello world");
        assert_eq!(event.get_sender_id(), "12345");
        assert_eq!(event.get_sender_name(), "TestUser");
        assert_eq!(event.get_group_id(), "67890");
        assert_eq!(event.get_self_id(), "99999");
        assert!(!event.is_admin());
        assert!(event.is_group);
        assert!(!event.is_private_chat());
    }

    #[test]
    fn test_py_astr_message_event_private_chat() {
        let event = PyAstrMessageEvent::new(
            "hello".to_string(),
            "12345".to_string(),
            "User".to_string(),
            String::new(),
            "99999".to_string(),
            true,
        );
        assert!(event.is_private_chat());
        assert!(!event.is_group);
        assert!(event.is_admin());
        assert_eq!(event.get_session_id(), "12345");
    }

    #[test]
    fn test_py_astr_message_event_session_id() {
        let group_event = PyAstrMessageEvent::new(
            "msg".to_string(),
            "user123".to_string(),
            "User".to_string(),
            "group456".to_string(),
            "bot789".to_string(),
            false,
        );
        assert_eq!(group_event.get_session_id(), "group456");

        let private_event = PyAstrMessageEvent::new(
            "msg".to_string(),
            "user123".to_string(),
            "User".to_string(),
            String::new(),
            "bot789".to_string(),
            false,
        );
        assert_eq!(private_event.get_session_id(), "user123");
    }

    #[test]
    fn test_py_astr_message_event_plain_result() {
        let event = PyAstrMessageEvent::new(
            "test".to_string(),
            "1".to_string(),
            "U".to_string(),
            String::new(),
            "2".to_string(),
            false,
        );
        let result = event.plain_result("Hello World");
        assert_eq!(result.chain, vec!["Hello World"]);
    }

    #[test]
    fn test_py_astr_message_event_stop_event() {
        let mut event = PyAstrMessageEvent::new(
            "test".to_string(),
            "1".to_string(),
            "U".to_string(),
            String::new(),
            "2".to_string(),
            false,
        );
        assert!(!event.is_stopped());
        event.stop_event();
        assert!(event.is_stopped());
        event.continue_event();
        assert!(!event.is_stopped());
    }

    #[test]
    fn test_py_astr_message_event_extras() {
        let mut event = PyAstrMessageEvent::new(
            "test".to_string(),
            "1".to_string(),
            "U".to_string(),
            String::new(),
            "2".to_string(),
            false,
        );
        event.set_extra("key1".to_string(), "value1".to_string());
        assert_eq!(
            event.get_extra("key1".to_string(), None),
            Some("value1".to_string())
        );
        assert_eq!(
            event.get_extra("missing".to_string(), Some("default".to_string())),
            Some("default".to_string())
        );
    }

    #[test]
    fn test_set_result_from_python_dataclass() {
        let result: Result<(), anyhow::Error> = Python::attach(|py| {
            let sys = py.import("sys")?;
            let path = sys.getattr("path")?;
            let project_root = std::env::current_dir()
                .expect("failed to get current dir")
                .canonicalize()
                .expect("failed to canonicalize");
            let stub_path = project_root
                .join("packages")
                .join("astrbot_pyo3_interface")
                .to_string_lossy()
                .to_string();
            path.call_method1("insert", (0, stub_path))?;
            
            let locals = pyo3::types::PyDict::new(py);
            let code = c"
from astrbot.core.message.message_event_result import MessageEventResult
result_obj = MessageEventResult().message('Hello from Python!')
";
            py.run(code, None, Some(&locals)).expect("failed to run Python code");
            
            let result_obj = locals.get_item("result_obj").expect("failed to get result_obj").expect("result_obj is None");
            
            let mut event = PyAstrMessageEvent::new(
                "test".to_string(),
                "1".to_string(),
                "U".to_string(),
                String::new(),
                "2".to_string(),
                false,
            );
            
            event.set_result(result_obj)?;
            
            let text = event.take_result_text().expect("no result text");
            assert!(text.contains("Hello"), "Unexpected result: {}", text);
            
            Ok(())
        });
        result.expect("test failed");
    }
}
