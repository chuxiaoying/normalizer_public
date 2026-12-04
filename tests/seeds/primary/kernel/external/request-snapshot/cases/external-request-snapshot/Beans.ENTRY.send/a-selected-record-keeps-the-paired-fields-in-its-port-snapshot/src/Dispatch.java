import normalizer.intrinsics.N;
record Draft(int sku, int units) {}
class Dispatch {
    @N.External
    private final Broker broker;
    Dispatch(Broker broker) { this.broker = broker; }

    int send(boolean priority) {
        Draft standard = new Draft(23, 5);
        Draft rush = new Draft(37, 11);
        Draft draft = priority ? rush : standard;
        broker.send(draft);
        return draft.units();
    }
}
class Broker { native void send(Draft draft); }
class Beans {
    static final Dispatch ENTRY = new Dispatch(new Broker());
}
