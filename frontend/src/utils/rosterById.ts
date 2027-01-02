import type { MemberWithUser } from '@peervox/shared';

const indexes = new WeakMap<readonly MemberWithUser[], ReadonlyMap<string, MemberWithUser>>();

/**
 * `members` by `userId`, the first row winning as `find` does. Built once per
 * array: the store replaces the array on every change, never mutates it. For
 * selectors that every row of a list runs on each store update.
 */
export function rosterById(members: readonly MemberWithUser[]): ReadonlyMap<string, MemberWithUser> {
  let index = indexes.get(members);
  if (!index) {
    const built = new Map<string, MemberWithUser>();
    for (const member of members) if (!built.has(member.userId)) built.set(member.userId, member);
    index = built;
    indexes.set(members, index);
  }
  return index;
}
