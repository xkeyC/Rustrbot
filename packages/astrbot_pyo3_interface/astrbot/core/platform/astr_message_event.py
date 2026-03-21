"""AstrMessageEvent - the event object passed to plugin handlers."""

from __future__ import annotations

from time import time
from typing import Any, TYPE_CHECKING

from astrbot.core.message.message_event_result import MessageEventResult, MessageChain, Plain, Image, Reply

if TYPE_CHECKING:
    pass


class MessageType:
    """消息类型。"""
    GROUP_MESSAGE = "group_message"
    FRIEND_MESSAGE = "friend_message"


class MockBot:
    """模拟 Bot 对象，用于 API 调用。"""

    def __init__(self, event: "AstrMessageEvent"):
        self._event = event
        self.api = MockAPI(event)


class MockAPI:
    """模拟 API 对象。"""

    def __init__(self, event: "AstrMessageEvent"):
        self._event = event

    async def call_action(self, action: str, **kwargs) -> dict:
        """调用 API 操作。"""
        return {}


class AstrMessageEvent:
    """消息事件对象。"""

    def __init__(
        self,
        message_str: str = "",
        message_obj: Any = None,
        session_id: str = "",
    ) -> None:
        self.message_str = message_str
        self.message_obj = message_obj
        self.role = "member"
        self.is_wake = False
        self.is_at_or_wake_command = False
        self._extras: dict[str, Any] = {}
        self._result: MessageEventResult | None = None
        self.created_at = time()
        self._bot: MockBot | None = None
        self._platform: str = "aiocqhttp"
        self._messages: list[Any] = []

    def get_message_str(self) -> str:
        """获取消息字符串。"""
        return self.message_str

    def get_sender_id(self) -> str:
        """获取消息发送者的 id。"""
        sender = getattr(self.message_obj, "sender", None)
        if sender:
            return str(getattr(sender, "user_id", ""))
        return ""

    def get_sender_name(self) -> str:
        """获取消息发送者的名称。"""
        sender = getattr(self.message_obj, "sender", None)
        if not sender:
            return ""
        return str(getattr(sender, "nickname", ""))

    def get_session_id(self) -> str:
        """获取会话 id。"""
        return getattr(self.message_obj, "session_id", "")

    def get_group_id(self) -> str:
        """获取群组 id。"""
        return str(getattr(self.message_obj, "group_id", ""))

    def get_self_id(self) -> str:
        """获取机器人自身的 id。"""
        return str(getattr(self.message_obj, "self_id", ""))

    def get_message_type(self) -> str:
        """获取消息类型。"""
        gid = self.get_group_id()
        if gid and gid != "0":
            return MessageType.GROUP_MESSAGE
        return MessageType.FRIEND_MESSAGE

    def is_private_chat(self) -> bool:
        """是否是私聊。"""
        return self.get_message_type() == MessageType.FRIEND_MESSAGE

    def is_admin(self) -> bool:
        """是否是管理员。"""
        return self.role == "admin"

    def set_result(self, result: MessageEventResult | str) -> None:
        """设置消息事件的结果。"""
        if isinstance(result, str):
            result = MessageEventResult().message(result)
        self._result = result

    def get_result(self) -> MessageEventResult | None:
        """获取消息事件的结果。"""
        return self._result

    def stop_event(self) -> None:
        """终止事件传播。"""
        if self._result is None:
            self.set_result(MessageEventResult().stop_event())
        else:
            self._result.stop_event()

    def continue_event(self) -> None:
        """继续事件传播。"""
        if self._result is None:
            self.set_result(MessageEventResult().continue_event())
        else:
            self._result.continue_event()

    def is_stopped(self) -> bool:
        """是否终止事件传播。"""
        if self._result is None:
            return False
        return self._result.is_stopped()

    def make_result(self) -> MessageEventResult:
        """创建一个空的消息事件结果。"""
        return MessageEventResult()

    def plain_result(self, text: str) -> MessageEventResult:
        """创建一个纯文本消息事件结果。"""
        return MessageEventResult().message(text)

    def image_result(self, url: str) -> MessageEventResult:
        """创建一个图片消息事件结果。"""
        return MessageEventResult().url_image(url)

    def set_extra(self, key: str, value: Any) -> None:
        """设置额外的信息。"""
        self._extras[key] = value

    def get_extra(self, key: str | None = None, default: Any = None) -> Any:
        """获取额外的信息。"""
        if key is None:
            return self._extras
        return self._extras.get(key, default)

    @property
    def unified_msg_origin(self) -> str:
        """
        获取统一消息来源标识。
        格式: "platform:MessageType:id"
        例如: "aiocqhttp:GroupMessage:123456"
        """
        msg_type = "GroupMessage" if self.get_group_id() and self.get_group_id() != "0" else "FriendMessage"
        target_id = self.get_group_id() if msg_type == "GroupMessage" else self.get_sender_id()
        if not target_id:
            target_id = self.get_session_id()
        return f"{self._platform}:{msg_type}:{target_id}"

    def chain_result(self, chain: list[Any]) -> MessageEventResult:
        """
        创建包含消息链的结果。
        
        :param chain: 消息组件列表 (Plain, Image, Reply 等)
        :return: MessageEventResult 对象
        """
        result = MessageEventResult()
        for comp in chain:
            result.chain.append(comp)
        return result

    def get_messages(self) -> list[Any]:
        """
        获取消息链列表。
        
        :return: 消息组件列表
        """
        if self._messages:
            return self._messages
        if self.message_obj and hasattr(self.message_obj, 'message'):
            return list(self.message_obj.message or [])
        return []

    @property
    def bot(self) -> MockBot:
        """获取 Bot 对象，用于 API 调用。"""
        if self._bot is None:
            self._bot = MockBot(self)
        return self._bot

    def set_platform(self, platform: str) -> None:
        """设置平台标识。"""
        self._platform = platform

    def set_messages(self, messages: list[Any]) -> None:
        """设置消息链。"""
        self._messages = messages
