"""Message components and event result types."""

from __future__ import annotations

import enum
from dataclasses import dataclass, field


@dataclass
class BaseMessageComponent:
    """消息组件基类。"""
    type: str = ""


@dataclass
class Plain(BaseMessageComponent):
    """纯文本组件。"""
    type: str = "Plain"
    text: str = ""


@dataclass
class Image(BaseMessageComponent):
    """图片组件。"""
    type: str = "Image"
    url: str = ""
    file: str = ""
    base64: str = ""

    @classmethod
    def fromURL(cls, url: str) -> Image:
        return cls(url=url)

    @classmethod
    def fromFileSystem(cls, path: str) -> Image:
        return cls(file=path)

    @classmethod
    def fromBase64(cls, b64: str) -> Image:
        return cls(base64=b64)


@dataclass
class At(BaseMessageComponent):
    """At 组件。"""
    type: str = "At"
    qq: str = ""
    name: str = ""


@dataclass
class Reply(BaseMessageComponent):
    """回复组件。"""
    type: str = "Reply"
    id: str = ""
    message_str: str = ""
    chain: list[BaseMessageComponent] = field(default_factory=list)


@dataclass
class MessageChain:
    """消息链。"""
    chain: list[BaseMessageComponent] = field(default_factory=list)
    use_t2i_: bool | None = None
    type: str | None = None

    def message(self, message: str) -> MessageChain:
        self.chain.append(Plain(text=message))
        return self

    def at(self, name: str, qq: str | int) -> MessageChain:
        self.chain.append(At(name=name, qq=str(qq)))
        return self

    def url_image(self, url: str) -> MessageChain:
        self.chain.append(Image.fromURL(url))
        return self

    def file_image(self, path: str) -> MessageChain:
        self.chain.append(Image.fromFileSystem(path))
        return self

    def use_t2i(self, use_t2i: bool) -> MessageChain:
        self.use_t2i_ = use_t2i
        return self

    def get_plain_text(self) -> str:
        return " ".join(
            comp.text for comp in self.chain if isinstance(comp, Plain)
        )


class EventResultType(enum.Enum):
    """事件处理结果类型。"""
    CONTINUE = enum.auto()
    STOP = enum.auto()


class ResultContentType(enum.Enum):
    """事件结果内容类型。"""
    GENERAL_RESULT = enum.auto()
    LLM_RESULT = enum.auto()


@dataclass
class MessageEventResult(MessageChain):
    """消息事件结果。"""
    result_type: EventResultType | None = EventResultType.CONTINUE
    result_content_type: ResultContentType | None = ResultContentType.GENERAL_RESULT

    def stop_event(self) -> MessageEventResult:
        self.result_type = EventResultType.STOP
        return self

    def continue_event(self) -> MessageEventResult:
        self.result_type = EventResultType.CONTINUE
        return self

    def is_stopped(self) -> bool:
        return self.result_type == EventResultType.STOP

    def set_result_content_type(self, typ: ResultContentType) -> MessageEventResult:
        self.result_content_type = typ
        return self


# 兼容别名
CommandResult = MessageEventResult
