import normalizer.intrinsics.N;

interface Quantity { int units(int scale); }
class Draft implements Quantity {
    final int count;
    Draft(int count) { this.count = count; }
    public int units(int scale) { return count * scale; }
}
class Dispatch {
    @N.External private final Broker broker;
    Dispatch(Broker broker) { this.broker = broker; }
    int send(int units) {
        Quantity draft = new Draft(units);
        broker.send(draft);
        return 0;
    }
}
class Broker { native void send(Quantity request); }
class Beans { static final Dispatch ENTRY = new Dispatch(new Broker()); }
