import normalizer.intrinsics.N;

interface Quantity { int units(); }
class Draft implements Quantity {
    private final int count;
    Draft(int count) { this.count = count; }
    public int units() { return count; }
}
class Reserve implements Quantity {
    private final int available;
    Reserve(int available) { this.available = available; }
    public int units() { return this.available + 1; }
}

class Dispatch {
    @N.External private final Broker broker;
    Dispatch(Broker broker) { this.broker = broker; }
    int send() {
        Quantity draft = new Draft(11);
        broker.send(draft);
        return 0;
    }
}
class Broker { native void send(Quantity request); }
class Beans { static final Dispatch ENTRY = new Dispatch(new Broker()); }
