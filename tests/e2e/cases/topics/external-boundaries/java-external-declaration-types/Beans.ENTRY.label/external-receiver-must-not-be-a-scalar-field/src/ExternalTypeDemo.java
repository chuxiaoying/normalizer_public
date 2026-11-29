import normalizer.intrinsics.N;
class ExternalTypeDemo {
    @N.External
    private final int port;
    ExternalTypeDemo(int port) { this.port = port; }
    String label(int id) { return "label"; }
}
class Beans {
    static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(0);
}
