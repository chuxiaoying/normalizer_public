import normalizer.intrinsics.N;
class E extends RuntimeException {}
class Ports { native boolean first() throws E; }
class Nest {
    static final Nest INSTANCE = new Nest(new Ports());
    @N.External private final Ports ports;
    Nest(Ports ports) { this.ports = ports; }
    boolean run(boolean enabled) {
        boolean value = false;
        boolean failed = false;
        try { if (enabled) value = ports.first(); }
        catch (E error) { failed = true; }
        return failed && value;
    }
}
