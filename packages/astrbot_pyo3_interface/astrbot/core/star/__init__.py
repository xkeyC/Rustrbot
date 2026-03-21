"""AstrBot core star module."""

from astrbot.core.star.base import Star
from astrbot.core.star.star import StarMetadata, star_map, star_registry
from astrbot.core.star.star_handler import (
    EventType,
    StarHandlerMetadata,
    StarHandlerRegistry,
    star_handlers_registry,
)

__all__ = [
    "Star",
    "StarMetadata",
    "star_map",
    "star_registry",
    "EventType",
    "StarHandlerMetadata",
    "StarHandlerRegistry",
    "star_handlers_registry",
]
