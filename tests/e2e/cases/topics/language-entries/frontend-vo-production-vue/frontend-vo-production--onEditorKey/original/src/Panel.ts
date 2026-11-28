interface KeyDispatch {
  preventDefault(): void
}

interface SubmitService {
  submit(): Promise<void>
}

/** @N external */
declare const eventDispatch: KeyDispatch
/** @N external */
declare const submitService: SubmitService

async function submit(): Promise<void> {
  await submitService.submit()
}

export function onEditorKey(key: string, shiftKey: boolean, isComposing: boolean): void {
  if (key !== "Enter" || shiftKey || isComposing) return
  eventDispatch.preventDefault()
  void submit()
}
