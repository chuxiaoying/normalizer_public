import normalizer.intrinsics.N;
class ExternalTypeDemo {
 @N.External private Port port;
 ExternalTypeDemo(Port port) { this.port = port; }
 int label(int value) { this.port = new Port(); return port.read(value); }
}
class Port { native int read(int value); }
class Beans { static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Port()); }
