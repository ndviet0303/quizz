/** Dialogs opened from the sidebar and from pages; the layout renders them once. */
export function useUi() {
  return {
    subjectDialog: useState<boolean>('ui-subject-dialog', () => false),
    importDialog: useState<boolean>('ui-import-dialog', () => false),
    /** Bumped after every successful import so open list pages can reload. */
    importTick: useState<number>('ui-import-tick', () => 0),
  }
}
