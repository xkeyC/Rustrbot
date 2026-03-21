"""Event message type filter."""

from astrbot.core.star.filter import EventMessageType, HandlerFilter


class EventMessageTypeFilter(HandlerFilter):
    """消息事件类型过滤器。"""

    def __init__(self, event_message_type: str) -> None:
        self.event_message_type = event_message_type

    def filter(self, event, cfg) -> bool:
        if self.event_message_type == EventMessageType.ALL:
            return True
        if self.event_message_type == EventMessageType.GROUP_MESSAGE:
            return not event.is_private_chat()
        if self.event_message_type == EventMessageType.PRIVATE_MESSAGE:
            return event.is_private_chat()
        return True
