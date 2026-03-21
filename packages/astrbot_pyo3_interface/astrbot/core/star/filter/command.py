"""Command filter for matching commands."""

import inspect
import re
from typing import Any

from astrbot.core.star.filter import HandlerFilter


class CommandFilter(HandlerFilter):
    """标准指令过滤器。"""

    def __init__(
        self,
        command_name: str,
        alias: set | None = None,
        handler_md=None,
        parent_command_names: list[str] | None = None,
        desc: str = "",
    ) -> None:
        self.command_name = command_name
        self.alias = alias if alias else set()
        self.parent_command_names = (
            parent_command_names if parent_command_names is not None else [""]
        )
        self.handler_md = handler_md
        self.desc = desc
        self._cmpl_cmd_names: list | None = None
        self.handler_params: dict[str, Any] = {}

    def init_handler_md(self, handler_md) -> None:
        self.handler_md = handler_md
        try:
            signature = inspect.signature(handler_md.handler)
            self.handler_params = {}
            idx = 0
            for k, v in signature.parameters.items():
                if idx < 2:
                    idx += 1
                    continue
                if v.default == inspect.Parameter.empty:
                    self.handler_params[k] = v.annotation
                else:
                    self.handler_params[k] = v.default
        except (ValueError, TypeError):
            self.handler_params = {}

    def get_handler_md(self):
        return self.handler_md

    def get_complete_command_names(self) -> list[str]:
        if self._cmpl_cmd_names is not None:
            return self._cmpl_cmd_names
        self._cmpl_cmd_names = [
            f"{parent} {cmd}" if parent else cmd
            for cmd in [self.command_name] + list(self.alias)
            for parent in self.parent_command_names or [""]
        ]
        return self._cmpl_cmd_names

    def filter(self, event, cfg) -> bool:
        if not event.is_at_or_wake_command:
            return False

        message_str = re.sub(r"\s+", " ", event.get_message_str().strip())
        for full_cmd in self.get_complete_command_names():
            if message_str.startswith(f"{full_cmd} ") or message_str == full_cmd:
                remaining = message_str[len(full_cmd) :].strip()
                params = remaining.split(" ") if remaining else []
                params = [p for p in params if p]
                event.set_extra("parsed_params", params)
                return True
        return False
