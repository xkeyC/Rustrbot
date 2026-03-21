"""Star handler metadata and event types."""

from __future__ import annotations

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
