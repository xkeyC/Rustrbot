"""Command group filter for nested command groups."""

from astrbot.core.star.filter import HandlerFilter
from astrbot.core.star.filter.command import CommandFilter


class CommandGroupFilter(HandlerFilter):
    """指令组过滤器。"""

    def __init__(
        self,
        group_name: str,
        alias: set | None = None,
        parent_group=None,
    ) -> None:
        self.group_name = group_name
        self.alias = alias if alias else set()
        self.sub_command_filters: list = []
        self.parent_group = parent_group
        self._cmpl_cmd_names: list | None = None

    def add_sub_command_filter(self, sub_command_filter) -> None:
        self.sub_command_filters.append(sub_command_filter)

    def get_complete_command_names(self) -> list[str]:
        if self._cmpl_cmd_names is not None:
            return self._cmpl_cmd_names

        parent_cmd_names = (
            self.parent_group.get_complete_command_names() if self.parent_group else []
        )

        if not parent_cmd_names:
            return [self.group_name] + list(self.alias)

        result = []
        candidates = [self.group_name] + list(self.alias)
        for parent_cmd_name in parent_cmd_names:
            for candidate in candidates:
                result.append(parent_cmd_name + " " + candidate)
        self._cmpl_cmd_names = result
        return result

    def startswith(self, message_str: str) -> bool:
        return message_str.startswith(tuple(self.get_complete_command_names()))

    def filter(self, event, cfg) -> bool:
        if not event.is_at_or_wake_command:
            return False
        return self.startswith(event.get_message_str().strip())
