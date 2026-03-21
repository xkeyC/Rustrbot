"""AstrBot Event Filter decorators."""

from astrbot.core.star.register import register_command as command
from astrbot.core.star.register import register_command_group as command_group
from astrbot.core.star.register import register_regex as regex
from astrbot.core.star.register import register_permission_type as permission_type
from astrbot.core.star.register import register_event_message_type as event_message_type
from astrbot.core.star.register import register_on_llm_request as on_llm_request
from astrbot.core.star.register import register_on_llm_response as on_llm_response
from astrbot.core.star.register import register_on_waiting_llm_request as on_waiting_llm_request
from astrbot.core.star.register import register_on_decorating_result as on_decorating_result
from astrbot.core.star.register import register_after_message_sent as after_message_sent
from astrbot.core.star.register import register_on_using_llm_tool as on_using_llm_tool
from astrbot.core.star.register import register_on_llm_tool_respond as on_llm_tool_respond
from astrbot.core.star.register import register_llm_tool as llm_tool
from astrbot.core.star.register import register_on_plugin_loaded as on_plugin_loaded
from astrbot.core.star.register import register_on_plugin_unloaded as on_plugin_unloaded
from astrbot.core.star.filter import EventMessageType

__all__ = [
    "command",
    "command_group",
    "regex",
    "permission_type",
    "event_message_type",
    "EventMessageType",
    "on_llm_request",
    "on_llm_response",
    "on_waiting_llm_request",
    "on_decorating_result",
    "after_message_sent",
    "on_using_llm_tool",
    "on_llm_tool_respond",
    "llm_tool",
    "on_plugin_loaded",
    "on_plugin_unloaded",
]
