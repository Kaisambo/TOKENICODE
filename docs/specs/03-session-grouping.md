# Спека 03 — Кастомные группировки сессий (как в claude-panel)

## Цель

Привести группировку сессий к модели нашей оболочки (`claude-panel`/`claude-code-deepseek-desktop`): у каждой сессии есть **пользовательская метка-группа** (строка), группы можно **переименовывать**, сессии **перемещать** между группами.

> **Уточнение (от заказчика):** группировка — **чисто визуальная**, только чтобы легче ориентироваться в нативной боковой панели. Workspace-scoped, как сейчас в Tokenicode. **Никаких кросс-проектных общих групп** — «Релиз» в проекте A и «Релиз» в проекте B это две независимые группы. Вопрос о глобальных группах не актуален.

## Контекст (что уже есть)

Tokenicode уже имеет группировку в `src/stores/groupStore.ts`:
- `SessionGroup { id, workspace, label, sessionIds, pinnedInGroup }`.
- `createGroup(workspace, label)`, `renameGroup(groupId, label)`, `deleteGroup(groupId)`, `addToGroup(sessionId, groupId)`, `reorderInGroup`, `pinInGroup/unpinInGroup`, `getGroupsForWorkspace`, `getGroupOfSession`.
- Сопутствующие: `groupDnd.ts` (drag-and-drop), `groupPersistence.ts` (персист), `groupSelectors.ts` (селекторы).
- UI: `src/components/conversations/ConversationList.tsx`, `SessionContextMenu.tsx`, `src/stores/sessionStore.ts`.

## Задача — свести модель к claude-panel

В нашей оболочке группировка проще и плоская: поле `group: string | null` у сессии + команда `renameGroup(from, to)` (переименование группы = массовое обновление метки). Нужно:

1. **Сверить модель** — понять, чем текущая `SessionGroup`-модель (workspace-скоп + pin + DND) отличается от плоской метки claude-panel, и какие сценарии пользователя она не покрывает.
2. **Обеспечить эквивалентные сценарии** claude-panel: назначить сессию в группу, создать группу, переименовать группу, удалить (пустую) группу, переместить сессию между группами, показать группы в сайдбаре.
3. **Заполнить пробелы** (что есть в claude-panel, но нет здесь — например, быстрое переименование группы из контекстного меню сессии; отображение неприсвоенных сессий как «без группы»).
4. **Персист** — группы должны переживать перезапуск (проверить `groupPersistence.ts`).

## Ключевые файлы

- `src/stores/groupStore.ts`, `groupPersistence.ts`, `groupSelectors.ts`, `groupDnd.ts`.
- `src/stores/sessionStore.ts`.
- `src/components/conversations/ConversationList.tsx`, `SessionContextMenu.tsx`.

## Критерии готовности

- Сессию можно вручную отнести к группе и убрать из неё.
- Группу можно создать/переименовать/удалить; переименование не теряет сессии.
- Сайдбар показывает группы; сессии без группы видны отдельно («без группы»).
- Группы персистятся между перезапусками.
- `tsc`/сборка чисто, существующие тесты не сломаны.

## Вне объёма

Вложенные группы, права/шаринг групп, порядок групп между workspace (если это уже не нужно — не трогать без причины).
