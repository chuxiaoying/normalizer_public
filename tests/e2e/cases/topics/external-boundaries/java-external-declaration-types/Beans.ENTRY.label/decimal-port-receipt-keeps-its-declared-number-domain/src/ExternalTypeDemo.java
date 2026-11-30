import normalizer.intrinsics.N;

class ExternalTypeDemo {
    @N.External
    private final Rates port;
    ExternalTypeDemo(Rates port) { this.port = port; }
    double label(int id) {
        return port.lookup(id);
    }
}
class Rates {
    native double lookup(int id);
}
class Beans {
    static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Rates());
}
