"""AstrBot API entry point."""

from astrbot.api import star
from astrbot.api.event import (
    AstrMessageEvent,
    MessageEventResult,
    filter,
)

__all__ = ["star", "AstrMessageEvent", "MessageEventResult", "filter"]
