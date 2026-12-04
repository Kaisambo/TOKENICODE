# Session grouping Implementation Plan

> For agentic workers: use executing-plans for inline execution.

**Goal:** Rename groups from a member session and distinguish ungrouped sessions.

**Architecture:** Keep `groupStore` and persisted IDs unchanged. Both menus use the group header editor.

**Tech Stack:** React, TypeScript, Zustand, Vitest.

## Global Constraints

Workspace-local groups only. Dissolving a populated group never deletes sessions. No schema migration.

---

- [ ] `SessionContextMenu.tsx`: accept `onRenameGroup?: (id: string) => void`; for `currentGroupId` close menu then invoke callback. Reword group dissolution separately from session deletion.
- [ ] `ConversationList.tsx`: pass `onRenameGroup={setRenamingGroupId}` beside `currentGroupId`.
- [ ] `SessionGroup.tsx`: after task groups, show ungrouped heading if `taskGroups.length > 0 && (dateGroups.length > 0 || pinnedItems.length > 0)`; place pinned rows immediately below it and before date sections.
- [ ] Exercise the mixed/empty/pinned-only cases and existing store, selector, persistence and DND tests; run TypeScript and Vite via the build script. Do not commit unrelated changes.
