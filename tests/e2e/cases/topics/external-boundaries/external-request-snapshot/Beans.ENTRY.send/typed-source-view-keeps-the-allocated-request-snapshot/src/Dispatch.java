import normalizer.intrinsics.N;

interface String { int sku(); int units(); }
final class Draft implements String {
    private final int sku;
    private final int units;
    Draft(int sku, int units) { this.sku = sku; this.units = units; }
    public int sku() { return sku; }
    public int units() { return units; }
}

class Dispatch {
    @N.External
    private final Broker broker;

    Dispatch(Broker broker) {
        this.broker = broker;
    }

    int send(int sku, int units, int revisedUnits) {
        String draft = new Draft(sku, units);
        broker.send(draft);
        draft = new Draft(sku, revisedUnits);
        broker.send(draft);
        return draft.units();
    }
}

class Broker {
    // Wire contract: snapshot both declared components at invocation.
    native void send(String draft);
}

class Beans {
    static final Dispatch ENTRY = new Dispatch(new Broker());
}
