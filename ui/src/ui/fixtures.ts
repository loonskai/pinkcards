// Shared fixed sample data for Storybook stories and visual regression tests.
// Never reads the clock, network, or localStorage.

export const SAMPLE_BUTTON_TEXT = {
  german: 'Alle 14 ausgewählten Karten exportieren',
  arabic: 'مزامنة جميع الكلمات المحددة الآن',
};

export const SAMPLE_TAGS = {
  tag: 'French',
  level: 'B2',
  language: 'FR',
  key: 'Space',
};

export const SAMPLE_SOURCES = [
  { id: 'readwise', name: 'Readwise', status: 'synced' as const, detail: undefined, meta: '42 highlights · synced 2h ago' },
  { id: 'zotero', name: 'Zotero', status: 'syncing' as const, detail: '12 of 34', meta: 'Pulling underlined notes' },
  { id: 'gsheets', name: 'Google Sheets', status: 'lost' as const, detail: undefined, meta: 'Share sheet with service account' },
  { id: 'anki', name: 'AnkiConnect', status: 'paused' as const, detail: undefined, meta: 'Anki desktop is not running' },
];
