import normalizer.intrinsics.N;

record Draft(int sku, int units) {}

class Dispatch {
    @N.External
    private final Broker broker;

    Dispatch(Broker broker) {
        this.broker = broker;
    }

    int send(@N.Nullable Draft draft) {
        if (draft == null) return 0;
        broker.send(draft);
        return 0;
    }
}

class Broker {
    native void send(Draft draft);
}

class Beans {
    static final Dispatch ENTRY = new Dispatch(new Broker());
}
