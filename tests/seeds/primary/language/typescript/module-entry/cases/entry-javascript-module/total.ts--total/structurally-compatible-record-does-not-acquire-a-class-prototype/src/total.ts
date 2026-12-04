class Participant {
    name = "guest";
}
export function total(): boolean {
    const record: Participant = { name: "guest" };
    return record instanceof Participant;
}
