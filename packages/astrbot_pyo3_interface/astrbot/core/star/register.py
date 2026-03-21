"""Handler registration decorators."""

from __future__ import annotations

import logging
from typing import Any, Callable

from astrbot.core.star.filter.command import CommandFilter
from astrbot.core.star.filter.command_group import CommandGroupFilter
from astrbot.core.star.filter.event_message_type import EventMessageTypeFilter
from astrbot.core.star.filter.permission import PermissionTypeFilter
from astrbot.core.star.filter.regex import RegexFilter
from astrbot.core.star.star import StarMetadata, star_map, star_registry
from astrbot.core.star.star_handler import (
    EventType,
    StarHandlerMetadata,
    star_handlers_registry,
)

logger = logging.getLogger("astrbot")


def get_handler_full_name(handler: Callable) -> str:
    return f"{handler.__module__}_{handler.__name__}"


def get_handler_or_create(
    handler: Callable,
    event_type: EventType,
    **kwargs,
) -> StarHandlerMetadata:
    handler_full_name = get_handler_full_name(handler)
    md = star_handlers_registry.get_handler_by_full_name(handler_full_name)
    if md:
        return md
    md = StarHandlerMetadata(
        event_type=event_type,
        handler_full_name=handler_full_name,
        handler_name=handler.__name__,
        handler_module_path=handler.__module__,
        handler=handler,
        event_filters=[],
    )
    if handler.__doc__:
        md.desc = handler.__doc__.strip()
    if "desc" in kwargs:
        md.desc = kwargs["desc"]
    star_handlers_registry.append(md)
    return md


def register_command(
    command_name: str | None = None,
    sub_command: str | None = None,
    alias: set | None = None,
    **kwargs,
):
    """注册一个 Command。"""
    if command_name is None:
        logger.warning("注册裸指令时未提供 command_name 参数。")
        return lambda f: f

    new_command = CommandFilter(command_name, alias, desc=kwargs.get("desc", ""))

    def decorator(awaitable):
        handler_md = get_handler_or_create(
            awaitable,
            EventType.AdapterMessageEvent,
            **kwargs,
        )
        new_command.init_handler_md(handler_md)
        handler_md.event_filters.append(new_command)
        return awaitable

    return decorator


def register_command_group(
    command_group_name: str | None = None,
    sub_command: str | None = None,
    alias: set | None = None,
    **kwargs,
):
    """注册一个 CommandGroup。"""
    if command_group_name is None:
        logger.warning("根指令组的名称未指定")
        return lambda f: f

    new_group = CommandGroupFilter(command_group_name, alias)

    def decorator(obj):
        handler_md = get_handler_or_create(
            obj,
            EventType.AdapterMessageEvent,
            **kwargs,
        )
        handler_md.event_filters.append(new_group)
        return RegisteringCommandable(new_group)

    return decorator


class RegisteringCommandable:
    """用于指令组级联注册。"""

    def __init__(self, parent_group: CommandGroupFilter) -> None:
        self.parent_group = parent_group

    def command(self, command_name: str, alias: set | None = None, **kwargs):
        new_command = CommandFilter(
            command_name,
            alias,
            parent_command_names=self.parent_group.get_complete_command_names(),
            desc=kwargs.get("desc", ""),
        )
        self.parent_group.add_sub_command_filter(new_command)

        def decorator(awaitable):
            handler_md = get_handler_or_create(
                awaitable,
                EventType.AdapterMessageEvent,
                **kwargs,
            )
            new_command.init_handler_md(handler_md)
            handler_md.event_filters.append(new_command)
            return awaitable

        return decorator

    def group(self, group_name: str, alias: set | None = None, **kwargs):
        new_group = CommandGroupFilter(
            group_name,
            alias,
            parent_group=self.parent_group,
        )
        self.parent_group.add_sub_command_filter(new_group)

        def decorator(obj):
            handler_md = get_handler_or_create(
                obj,
                EventType.AdapterMessageEvent,
                **kwargs,
            )
            handler_md.event_filters.append(new_group)
            return RegisteringCommandable(new_group)

        return decorator


def register_regex(regex: str, **kwargs):
    """注册一个 Regex。"""

    def decorator(awaitable):
        handler_md = get_handler_or_create(
            awaitable,
            EventType.AdapterMessageEvent,
            **kwargs,
        )
        handler_md.event_filters.append(RegexFilter(regex))
        return awaitable

    return decorator


def register_permission_type(permission_type: str, raise_error: bool = True):
    """注册一个 PermissionType。"""

    def decorator(awaitable):
        handler_md = get_handler_or_create(awaitable, EventType.AdapterMessageEvent)
        handler_md.event_filters.append(
            PermissionTypeFilter(permission_type, raise_error),
        )
        return awaitable

    return decorator


def register_event_message_type(event_message_type: str, **kwargs):
    """注册一个 EventMessageType。"""

    def decorator(awaitable):
        handler_md = get_handler_or_create(
            awaitable,
            EventType.AdapterMessageEvent,
            **kwargs,
        )
        handler_md.event_filters.append(EventMessageTypeFilter(event_message_type))
        return awaitable

    return decorator


def register_on_plugin_loaded(**kwargs):
    """当有插件加载完成时。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnPluginLoadedEvent, **kwargs)
        return awaitable
    return decorator


def register_on_plugin_unloaded(**kwargs):
    """当有插件卸载完成时。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnPluginUnloadedEvent, **kwargs)
        return awaitable
    return decorator


def register_on_llm_request(**kwargs):
    """当有 LLM 请求时的事件。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnLLMRequestEvent, **kwargs)
        return awaitable
    return decorator


def register_on_llm_response(**kwargs):
    """当有 LLM 响应后的事件。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnLLMResponseEvent, **kwargs)
        return awaitable
    return decorator


def register_on_waiting_llm_request(**kwargs):
    """当等待调用 LLM 时的通知事件。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnWaitingLLMRequestEvent, **kwargs)
        return awaitable
    return decorator


def register_on_decorating_result(**kwargs):
    """在发送消息前的事件。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnDecoratingResultEvent, **kwargs)
        return awaitable
    return decorator


def register_after_message_sent(**kwargs):
    """在消息发送后的事件。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnAfterMessageSentEvent, **kwargs)
        return awaitable
    return decorator


def register_on_using_llm_tool(**kwargs):
    """当调用函数工具前的事件。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnUsingLLMToolEvent, **kwargs)
        return awaitable
    return decorator


def register_on_llm_tool_respond(**kwargs):
    """当调用函数工具后的事件。"""
    def decorator(awaitable):
        _ = get_handler_or_create(awaitable, EventType.OnLLMToolRespondEvent, **kwargs)
        return awaitable
    return decorator


def register_llm_tool(name: str | None = None, **kwargs):
    """为函数调用添加工具。"""
    def decorator(awaitable):
        return awaitable
    return decorator
