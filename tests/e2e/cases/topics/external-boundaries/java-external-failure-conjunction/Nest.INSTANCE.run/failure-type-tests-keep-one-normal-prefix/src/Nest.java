import normalizer.intrinsics.N;
class A extends RuntimeException {}
class B extends RuntimeException {}
class C extends RuntimeException {}
class Ready {}
class Failed {}
class Ports {
    native boolean first() throws A;
    native boolean second() throws B;
    native boolean third() throws C;
}
class Nest {
    static final Nest INSTANCE = new Nest(new Ports());
    @N.External private final Ports ports;
    Nest(Ports ports) { this.ports = ports; }

    boolean failedA() {
        Object ready = new Ready();
        Object failed = new Failed();
        Object result = ready;
        boolean ignored = false;
        try { ignored = ports.first(); }
        catch (A error) { result = failed; }
        return result instanceof Failed;
    }

    boolean failedB() {
        Object ready = new Ready();
        Object failed = new Failed();
        Object result = ready;
        boolean ignored = false;
        try { ignored = ports.second(); }
        catch (B error) { result = failed; }
        return result instanceof Failed;
    }

    boolean run() {
        boolean go = failedA() ? failedB() : false;
        Object ready = new Ready();
        Object failed = new Failed();
        Object result = ready;
        boolean ignored = false;
        try { if (go) ignored = ports.third(); }
        catch (C error) { result = failed; }
        return result instanceof Failed;
    }
}
