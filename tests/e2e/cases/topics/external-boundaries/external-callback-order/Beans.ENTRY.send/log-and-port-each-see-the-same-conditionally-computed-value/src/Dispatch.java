import normalizer.intrinsics.N;

class Gate { native void send(int amount); }
class Dispatch {

    @N.External private final Gate gate;
    @N.EntryState int logged;

    Dispatch(Gate gate) { this.gate = gate; }

    int send(boolean active, boolean approved, boolean issued) {
        int amount = active && approved ? 3 : 8;
        if (issued) {
            logged = amount;
            gate.send(amount);
        }
        return amount;
    }
}
class Beans {
    static final Dispatch ENTRY = new Dispatch(new Gate());
}
