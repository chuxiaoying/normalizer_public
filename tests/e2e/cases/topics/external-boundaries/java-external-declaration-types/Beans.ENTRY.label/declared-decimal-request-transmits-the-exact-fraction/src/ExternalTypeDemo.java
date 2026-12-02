import normalizer.intrinsics.N;

class ExternalTypeDemo {
    @N.External private final Rates port;
    ExternalTypeDemo(Rates port) { this.port = port; }
    boolean label() { return port.lookup(0.125) == 0.5; }
}
class Rates {
    native double lookup(double value);
}
class Beans {
    static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Rates());
}
