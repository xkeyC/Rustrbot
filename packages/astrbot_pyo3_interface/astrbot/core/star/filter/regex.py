"""Regex filter for pattern matching."""

import re

from astrbot.core.star.filter import HandlerFilter


class RegexFilter(HandlerFilter):
    """正则表达式过滤器。"""

    def __init__(self, regex: str) -> None:
        self.regex_str = regex
        self.regex = re.compile(regex)

    def filter(self, event, cfg) -> bool:
        return bool(self.regex.search(event.get_message_str().strip()))
