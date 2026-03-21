"""AstrBot Star API re-exports."""

from __future__ import annotations

import os
from pathlib import Path
from typing import TYPE_CHECKING, Any, Optional

from astrbot.core.star.base import Star
from astrbot.core.star.star import StarMetadata, star_map, star_registry

if TYPE_CHECKING:
    from astrbot.core.message.message_event_result import MessageChain


class StarTools:
    """工具类，提供插件数据目录等常用功能。"""

    _data_root: Optional[Path] = None

    @classmethod
    def set_data_root(cls, root: Path | str) -> None:
        """设置数据根目录。"""
        cls._data_root = Path(root)

    @classmethod
    def get_data_dir(cls, plugin_name: str) -> Path:
        """
        获取插件的数据目录路径。
        
        :param plugin_name: 插件名称
        :return: 插件数据目录的 Path 对象
        """
        if cls._data_root is None:
            cls._data_root = Path("data") / "plugins"
        
        data_dir = cls._data_root / plugin_name
        data_dir.mkdir(parents=True, exist_ok=True)
        return data_dir


class Context:
    """
    插件上下文对象，提供对 AstrBot 核心功能的访问。
    """

    def __init__(
        self,
        message_history_manager: Any = None,
        llm_provider: Any = None,
        send_message_func: Any = None,
    ) -> None:
        self._message_history_manager = message_history_manager
        self._llm_provider = llm_provider
        self._send_message_func = send_message_func

    @property
    def message_history_manager(self) -> Any:
        """获取消息历史管理器。"""
        return self._message_history_manager

    def get_using_provider(self) -> Any:
        """获取当前使用的 LLM Provider。"""
        return self._llm_provider

    async def send_message(self, target: str, message_chain: "MessageChain") -> bool:
        """
        发送消息到指定目标。
        
        :param target: 目标标识，格式如 "aiocqhttp:GroupMessage:123456"
        :param message_chain: 消息链对象
        :return: 是否发送成功
        """
        if self._send_message_func is not None:
            if callable(self._send_message_func):
                result = self._send_message_func(target, message_chain)
                if hasattr(result, '__await__'):
                    return await result
                return result
        return False


__all__ = ["Star", "StarMetadata", "star_map", "star_registry", "Context", "StarTools"]
