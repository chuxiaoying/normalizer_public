import normalizer.intrinsics.N;
class NErr extends RuntimeException {}
class OtherErr extends RuntimeException {}
class Ports { native boolean first(int id); native boolean second(int id) throws NErr, OtherErr; native boolean third(int id); }
class Nest {
  static final Nest INSTANCE = new Nest(new Ports());
  @N.External private final Ports client;
  Nest(Ports client) { this.client = client; }
  boolean failed(int id) {
    try { return client.second(id) && false; } catch (NErr e) { return true; }
  }
  boolean run(int id) { return (client.first(id) ? false : failed(id)) && client.third(id); }
}
