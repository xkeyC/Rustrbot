"""AstrBot Star API re-exports."""

from astrbot.core.star.base import Star
from astrbot.core.star.star import StarMetadata, star_map, star_registry

__all__ = ["Star", "StarMetadata", "star_map", "star_registry"]
