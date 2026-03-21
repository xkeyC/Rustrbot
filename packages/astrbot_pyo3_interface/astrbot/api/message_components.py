"""Message components API - re-exports from core."""

from astrbot.core.message.message_event_result import (
    BaseMessageComponent,
    Plain,
    Image,
    At,
    Reply,
    MessageChain,
)

__all__ = ["BaseMessageComponent", "Plain", "Image", "At", "Reply", "MessageChain"]
