class __proto__ extends Error {}

interface ProfileClient {
  /** @N rejects __proto__ */
  refresh(accountId: number): Promise<number>;
}

/** @N external */
declare const profileClient: ProfileClient;

/** @N entryState */
const page = {score: 0};

export async function onLoad(accountId: number): Promise<void> {
  const score = await profileClient.refresh(accountId);
  page.score = score;
}
