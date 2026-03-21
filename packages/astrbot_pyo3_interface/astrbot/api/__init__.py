"""AstrBot API entry point."""

import logging

from astrbot.api import star
from astrbot.api.event import (
    AstrMessageEvent,
    MessageEventResult,
    filter,
)
from astrbot.api import message_components

logger = logging.getLogger("astrbot")

__all__ = ["star", "AstrMessageEvent", "MessageEventResult", "filter", "message_components", "logger"]
