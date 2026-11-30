import normalizer.intrinsics.N;

class ExternalTypeDemo {
    @N.External
    private final Records port;
    ExternalTypeDemo(Records port) { this.port = port; }
    int label(int id) {
        Packet packet = port.lookup(id);
        return packet.amount.value;
    }
}
class Records {
    native Packet lookup(int id);
}
class Packet { boolean approved; Amount amount; }
class Amount { int value; }

class Beans {
    static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Records());
}
