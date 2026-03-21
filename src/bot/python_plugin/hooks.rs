#![allow(dead_code)]

use pyo3::prelude::*;
use tracing::info;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookType {
    OnLLMRequest,
    OnLLMResponse,
    OnWaitingLLMRequest,
    OnDecoratingResult,
    AfterMessageSent,
    OnUsingLLMTool,
    OnLLMToolRespond,
}

pub fn dispatch_hook(hook_type: HookType) -> pyo3::PyResult<()> {
    Python::attach(|py| {
        let handler_registry = py.import("astrbot.core.star.star_handler")?;
        let registry = handler_registry.getattr("star_handlers_registry")?;

        let event_type_name = match hook_type {
            HookType::OnLLMRequest => "OnLLMRequestEvent",
            HookType::OnLLMResponse => "OnLLMResponseEvent",
            HookType::OnWaitingLLMRequest => "OnWaitingLLMRequestEvent",
            HookType::OnDecoratingResult => "OnDecoratingResultEvent",
            HookType::AfterMessageSent => "OnAfterMessageSentEvent",
            HookType::OnUsingLLMTool => "OnUsingLLMToolEvent",
            HookType::OnLLMToolRespond => "OnLLMToolRespondEvent",
        };

        let event_type_mod = py.import("astrbot.core.star.star_handler")?;
        let event_type = event_type_mod
            .getattr("EventType")?
            .getattr(event_type_name)?;

        let handlers = registry.call_method1("get_handlers_by_event_type", (event_type, true))?;

        let handler_count: usize = handlers.call_method0("__len__")?.extract()?;
        if handler_count == 0 {
            return Ok(());
        }

        info!("分发 {:?} hook 到 {} 个 handler", hook_type, handler_count);

        Ok(())
    })
}
