// One selected App.vue instance. This is the host-to-application binding, not a raw DOM event.
/** @N entryState */
const query = { value: '' }
/** @N entryState */
const draft = { value: '' }
/** @N entryState */
const problem = { value: '' }
/** @N entryState */
const notice = { value: '' }
/** @N entryState */
const busy = { value: false }
/** @N entryState */
const loading = { value: true }

/** @N entryState */
const account = { value: 'lin' }
/** @N entryState */
const mention = { value: '' }
/** @N entryState */
const invitee = { value: '' }

// App.vue: the global search input's v-model, after Vue has delivered the string.
export function onSearchValueChanged(value: string): void {
  query.value = value
}

/** @N componentProp Input#global-search.value */
export function searchValue(): string {
  return query.value
}

// App.vue: the composer textarea's v-model, after Vue has delivered the string.
export function onDraftValueChanged(value: string): void {
  draft.value = value
}

/** @N componentProp Textarea#message-composer.value */
export function draftValue(): string {
  return draft.value
}

// App.vue: @click on the banner's “关闭提示” button, only dispatched while mounted.
export function onCloseNotice(): void {
  problem.value = ''
  notice.value = ''
}

/** @N componentProp Select#demo-account.disabled */
export function accountDisabled(): boolean {
  return busy.value || loading.value
}

/** @N componentProp Div#notice-banner.role */
export function noticeRole(): string {
  return problem.value ? 'alert' : 'status'
}

/** @N componentProp H2#welcome.textContent */
export function welcomeTitle(): string {
  return loading.value ? '正在连接' : '选一个会话，聊点什么'
}

// Vue delivers these option values as strings on the mounted select.
export function onAccountValueChanged(value: string): void {
  account.value = value
}

/** @N componentProp Select#demo-account.value */
export function accountValue(): string {
  return account.value
}

export function onMentionChanged(value: string): void {
  mention.value = value
}

/** @N componentProp Select#mention-member.value */
export function mentionValue(): string {
  return mention.value
}

export function onInviteeChanged(value: string): void {
  invitee.value = value
}

/** @N componentProp Select#invitee.value */
export function inviteeValue(): string {
  return invitee.value
}

/** @N componentProp Button#invite-member.disabled */
export function inviteDisabled(): boolean {
  return busy.value || !invitee.value
}

/** @N componentProp Div#notice-banner.textContent */
export function noticeText(): string {
  return problem.value || notice.value
}
