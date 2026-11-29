/** @N entryState */
const panel = { total: 0 };

class PrimaryFailure extends Error {}
class RecoveryFailure extends Error {}
class TimeoutRecovery extends Error {}

interface Reader {
  /** @N rejects PrimaryFailure */
  read(): Promise<number>;
}
interface Backup {
  /**
   * @N rejects RecoveryFailure
   * @N rejects TimeoutRecovery
   */
  read(previous: number): Promise<number>;
}
/** @N external */
declare const reader: Reader;
/** @N external */
declare const backup: Backup;

export async function onLoad(): Promise<void> {
  try {
    const amount = await reader.read();
    panel.total = amount;
  } catch (error) {
    const previous = panel.total;
    const recovered = await backup.read(previous);
    panel.total = recovered;
  }
}
