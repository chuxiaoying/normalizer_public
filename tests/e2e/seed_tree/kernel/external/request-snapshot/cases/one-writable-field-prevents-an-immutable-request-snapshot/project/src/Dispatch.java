import normalizer.intrinsics.N;

final class String {
    final int sku;
    int units;
    String(int sku, int units) { this.sku = sku; this.units = units; }
}

class Dispatch {
    @N.External
    private final Broker broker;

    Dispatch(Broker broker) {
        this.broker = broker;
    }

    int send(int sku, int units, int revisedUnits) {
        String draft = new String(sku, units);
        broker.send(draft);
        draft = new String(sku, revisedUnits);
        broker.send(draft);
        return draft.units;
    }
}

class Broker {
    native void send(String draft);
}

class Beans {
    static final Dispatch ENTRY = new Dispatch(new Broker());
}
