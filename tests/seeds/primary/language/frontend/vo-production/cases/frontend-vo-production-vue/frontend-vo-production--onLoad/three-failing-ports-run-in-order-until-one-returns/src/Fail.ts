/** @N entryState */
const state = { accepted: false };
class FirstError extends Error {}
class SecondError extends Error {}
class ThirdError extends Error {}
interface Ports {
  /** @N rejects FirstError */
  first(): Promise<boolean>;
  /** @N rejects SecondError */
  second(): Promise<boolean>;
  /** @N rejects ThirdError */
  third(): Promise<boolean>;
}
/** @N external */
declare const ports: Ports;
export async function onLoad(): Promise<void> {
  try {
    const a = await ports.first();
    state.accepted = a;
  } catch (error) {
    try {
      const b = await ports.second();
      state.accepted = b;
    } catch (other) {
      try {
        const c = await ports.third();
        state.accepted = c;
      } catch (last) {
        state.accepted = true;
      }
    }
  }
}
