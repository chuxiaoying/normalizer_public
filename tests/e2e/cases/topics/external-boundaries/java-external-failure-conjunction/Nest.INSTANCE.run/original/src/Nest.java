import normalizer.intrinsics.N;
class NErr extends RuntimeException {}
class Ports { native boolean ok(int id) throws NErr; native boolean ok2(int id) throws NErr; native boolean ok3(int id) throws NErr; }
class Nest {
    static final Nest INSTANCE = new Nest(new Ports());
    @N.External private final Ports client;
    Nest(Ports client) { this.client = client; }
    boolean run(int id) {
        return (client.ok(id) && client.ok2(id)) && client.ok3(id);
    }
}
