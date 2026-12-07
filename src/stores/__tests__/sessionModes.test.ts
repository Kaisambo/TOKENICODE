import { describe, it, expect } from 'vitest';
import { mapSessionModeToPermissionMode } from '../settingsStore';

describe('session modes', () => {
  it('maps every UI mode to the CLI permission mode', () => {
    expect(mapSessionModeToPermissionMode('code')).toBe('acceptEdits');
    expect(mapSessionModeToPermissionMode('ask')).toBe('default');
    expect(mapSessionModeToPermissionMode('auto')).toBe('auto');
    expect(mapSessionModeToPermissionMode('plan')).toBe('plan');
    expect(mapSessionModeToPermissionMode('bypass')).toBe('bypassPermissions');
  });
});
