import type { GroupPermission, SpaceRole } from '~/types/api';

/** 界面统一使用 读 / 写 / 管理；底层 API 仍使用 VIEWER / EDITOR / ADMIN。 */
export const permissionOptions: { value: GroupPermission; role: SpaceRole; label: string }[] = [
  { value: 'READ', role: 'VIEWER', label: '只读' },
  { value: 'WRITE', role: 'EDITOR', label: '读写' },
  { value: 'MANAGE', role: 'ADMIN', label: '管理' },
];

export function roleToPermission(role: SpaceRole): GroupPermission {
  if (role === 'OWNER' || role === 'ADMIN') return 'MANAGE';
  if (role === 'EDITOR') return 'WRITE';
  return 'READ';
}

export function permissionToRole(permission: string): SpaceRole {
  if (permission === 'MANAGE') return 'ADMIN';
  if (permission === 'WRITE') return 'EDITOR';
  if (permission === 'READ') return 'VIEWER';
  return 'VIEWER';
}

export function roleLabel(role: SpaceRole): string {
  if (role === 'OWNER') return '所有者';
  if (role === 'ADMIN') return '管理';
  if (role === 'EDITOR') return '读写';
  return '只读';
}

export function permissionLabel(permission: string): string {
  return permissionOptions.find((item) => item.value === permission)?.label ?? permission;
}
