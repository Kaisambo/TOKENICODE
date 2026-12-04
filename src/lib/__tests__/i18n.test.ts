import { afterEach, expect, it } from 'vitest';
import { useSettingsStore } from '../../stores/settingsStore';
import { t } from '../i18n';

const initial = useSettingsStore.getInitialState();
afterEach(() => useSettingsStore.setState(initial));

it('starts in Russian and switches back and forth without changing message keys', () => {
  expect(initial.locale).toBe('ru');
  expect(t('common.cancel')).toBe('Отмена');
  useSettingsStore.getState().toggleLocale();
  expect(t('common.cancel')).toBe('Cancel');
  useSettingsStore.getState().toggleLocale();
  expect(t('common.cancel')).toBe('Отмена');
  expect(t('missing.example')).toBe('missing.example');
});
