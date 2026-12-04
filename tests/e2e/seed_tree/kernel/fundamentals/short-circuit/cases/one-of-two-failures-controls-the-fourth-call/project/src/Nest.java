import normalizer.intrinsics.N;
class FirstError extends RuntimeException {}
class SecondError extends RuntimeException {}
class OtherError extends RuntimeException {}
class ThirdError extends RuntimeException {}
class Ports {
  native boolean first() throws FirstError;
  native boolean second() throws SecondError, OtherError;
  native boolean third() throws ThirdError;
  native boolean fourth();
}
class Nest {
  static final Nest INSTANCE = new Nest(new Ports());
  @N.External private final Ports ports;
  Nest(Ports ports) { this.ports = ports; }
  boolean run() {
    try { return ports.first() && false; }
    catch (FirstError a) {
      try { return ports.second() && false; }
      catch (SecondError b) {
        try { return ports.third() && false; }
        catch (ThirdError c) { return ports.fourth() && false; }
      }
    }
  }
}
