interface Rec { total: number; child: Rec }

/** @N entryState */
const view = { total: 0 };

export async function onLoad(input: Rec): Promise<void> {
  view.total = input.child.total;
}
