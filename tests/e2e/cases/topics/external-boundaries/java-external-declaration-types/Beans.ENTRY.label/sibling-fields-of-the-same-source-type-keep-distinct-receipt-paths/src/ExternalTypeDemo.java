import normalizer.intrinsics.N;
class ExternalTypeDemo {
    @N.External private final Records port;
    ExternalTypeDemo(Records port) { this.port = port; }
    int label(int id) { return port.lookup(id).right.value; }
}
class Records { native Packet lookup(int id); }
class Packet { String left; String right; }
class String { int value; }
class Beans { static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Records()); }
