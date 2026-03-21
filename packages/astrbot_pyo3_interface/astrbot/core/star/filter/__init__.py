"""Handler filter base class."""

import abc


class HandlerFilter(abc.ABC):
    @abc.abstractmethod
    def filter(self, event, cfg) -> bool:
        """是否应当被过滤"""
        raise NotImplementedError


class PermissionType:
    """权限类型。"""
    ADMIN = "admin"
    MEMBER = "member"


class EventMessageType:
    """消息事件类型。"""
    GROUP_MESSAGE = "group_message"
    PRIVATE_MESSAGE = "private_message"
    ALL = "all"
