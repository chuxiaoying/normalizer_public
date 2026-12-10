import normalizer.intrinsics.N;

class Gate {
    boolean enabled;
}

class GateRead {
    @N.EntryState Gate gate;

    boolean run() {
        return gate.enabled;
    }
}

class Beans {
    static final GateRead ENTRY = new GateRead();

    static {
        ENTRY.gate = new Gate();
    }
}
