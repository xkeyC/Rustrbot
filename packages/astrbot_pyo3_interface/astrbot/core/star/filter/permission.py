"""Permission type filter."""

from astrbot.core.star.filter import HandlerFilter, PermissionType


class PermissionTypeFilter(HandlerFilter):
    """权限类型过滤器。"""

    def __init__(self, permission_type: str, raise_error: bool = True) -> None:
        self.permission_type = permission_type
        self.raise_error = raise_error

    def filter(self, event, cfg) -> bool:
        if self.permission_type == PermissionType.ADMIN:
            return event.is_admin()
        return True
