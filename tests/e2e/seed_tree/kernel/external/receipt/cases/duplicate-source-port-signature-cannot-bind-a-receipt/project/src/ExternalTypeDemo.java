import normalizer.intrinsics.N;
class ExternalTypeDemo {
    @N.External
    private final Records port;
    ExternalTypeDemo(Records port) { this.port = port; }
    String label(int id) { return port.lookup(id); }
}
class Records {
    native String lookup(int id);
    native String lookup(int code);
}
class Beans {
    static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Records());
}
