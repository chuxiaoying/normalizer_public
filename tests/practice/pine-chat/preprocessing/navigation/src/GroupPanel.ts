// One selected App.vue instance. The back button and the group settings button share the panel state.
/** @N entryState */
const panel = { value: false }

// App.vue: this button exists only in the selected group conversation.
export function onGroupSettingsClick(): void {
  panel.value = !panel.value
}

/** @N componentProp Button#group-settings.aria-expanded */
export function groupExpanded(): boolean {
  return panel.value
}

/** @N entryState */
const activeId = { value: '' }

// The back button is mounted for either a group or a direct conversation.
export function onBackClick(): void {
  activeId.value = ''
  panel.value = false
}
