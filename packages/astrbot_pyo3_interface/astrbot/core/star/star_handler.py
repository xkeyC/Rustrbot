"""Star handler metadata and event types."""

from __future__ import annotations

import asyncio
import enum
from dataclasses import dataclass, field
from typing import Any, Generic, TypeVar

from astrbot.core.star.filter import HandlerFilter

T = TypeVar("T")


class EventType(enum.Enum):
    """AstrBot 内部事件类型。"""

    OnAstrBotLoadedEvent = enum.auto()
    OnPlatformLoadedEvent = enum.auto()
    AdapterMessageEvent = enum.auto()
    OnWaitingLLMRequestEvent = enum.auto()
    OnLLMRequestEvent = enum.auto()
    OnLLMResponseEvent = enum.auto()
    OnDecoratingResultEvent = enum.auto()
    OnCallingFuncToolEvent = enum.auto()
    OnUsingLLMToolEvent = enum.auto()
    OnLLMToolRespondEvent = enum.auto()
    OnAfterMessageSentEvent = enum.auto()
    OnPluginErrorEvent = enum.auto()
    OnPluginLoadedEvent = enum.auto()
    OnPluginUnloadedEvent = enum.auto()


@dataclass
class StarHandlerMetadata(Generic[T]):
    """描述一个 Star 所注册的某一个 Handler。"""

    event_type: EventType
    handler_full_name: str
    handler_name: str
    handler_module_path: str
    handler: T
    event_filters: list[HandlerFilter] = field(default_factory=list)
    desc: str = ""
    extras_configs: dict = field(default_factory=dict)
    enabled: bool = True


class StarHandlerRegistry:
    """全局 Handler 注册表。"""

    def __init__(self) -> None:
        self.star_handlers_map: dict[str, StarHandlerMetadata] = {}
        self._handlers: list[StarHandlerMetadata] = []

    def append(self, handler: StarHandlerMetadata) -> None:
        if "priority" not in handler.extras_configs:
            handler.extras_configs["priority"] = 0
        self.star_handlers_map[handler.handler_full_name] = handler
        self._handlers.append(handler)
        self._handlers.sort(key=lambda h: -h.extras_configs["priority"])

    def get_handler_by_full_name(self, full_name: str) -> StarHandlerMetadata | None:
        return self.star_handlers_map.get(full_name)

    def get_handlers_by_event_type(
        self,
        event_type: EventType,
        only_activated: bool = True,
    ) -> list[StarHandlerMetadata]:
        from astrbot.core.star.star import star_map

        handlers = []
        for handler in self._handlers:
            if handler.event_type != event_type:
                continue
            if not handler.enabled:
                continue
            if only_activated:
                plugin = star_map.get(handler.handler_module_path)
                if not (plugin and plugin.activated):
                    continue
            handlers.append(handler)
        return handlers

    def remove_by_module(self, module_name: str) -> None:
        self._handlers = [
            h for h in self._handlers if h.handler_module_path != module_name
        ]
        for key in list(self.star_handlers_map.keys()):
            if self.star_handlers_map[key].handler_module_path == module_name:
                del self.star_handlers_map[key]

    def clear(self) -> None:
        self.star_handlers_map.clear()
        self._handlers.clear()

    def __iter__(self):
        return iter(self._handlers)

    def __len__(self) -> int:
        return len(self._handlers)


star_handlers_registry: StarHandlerRegistry = StarHandlerRegistry()


async def _run_handler_with_init(
    star_metadata: dict,
    handler_md,
    event,
    context_cls,
) -> Any:
    """Internal async function to instantiate Star and run handler."""
    star_cls_attr = star_metadata.get("star_cls")
    
    if star_cls_attr is None:
        star_cls_type = star_metadata.get("star_cls_type")
        if star_cls_type is None:
            raise RuntimeError("Star class type not found")
        
        context = context_cls()
        config = star_metadata.get("config", {})
        if config is None:
            config = {}
        
        instance = star_cls_type(context, config)
        star_metadata["star_cls"] = instance
        star_instance = instance
    else:
        star_instance = star_cls_attr
    
    handler_fn = handler_md.handler
    result = await handler_fn(star_instance, event)
    return result


def execute_handler_async(
    star_metadata: dict,
    handler_md,
    event,
    context_cls,
) -> Any:
    """Execute a handler with proper async context.
    
    This function ensures:
    1. A new event loop is created and set as current
    2. The Star class is instantiated inside a running loop
    3. The handler is executed
    
    Args:
        star_metadata: Star metadata dict (star_cls_type, config, etc.)
        handler_md: Handler metadata with handler function
        event: The event object to pass to handler
        context_cls: Context class to instantiate for Star __init__
    
    Returns:
        The handler result
    """
    loop = asyncio.new_event_loop()
    asyncio.set_event_loop(loop)
    try:
        coroutine = _run_handler_with_init(
            star_metadata,
            handler_md,
            event,
            context_cls,
        )
        return loop.run_until_complete(coroutine)
    finally:
        loop.close()
