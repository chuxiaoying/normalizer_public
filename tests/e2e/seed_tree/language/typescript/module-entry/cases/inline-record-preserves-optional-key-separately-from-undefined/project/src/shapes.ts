export function presence(input: { amount?: number | undefined }): boolean {
  return 'amount' in input;
}
