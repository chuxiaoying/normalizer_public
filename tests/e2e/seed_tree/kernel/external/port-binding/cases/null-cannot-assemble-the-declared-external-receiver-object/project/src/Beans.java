import normalizer.intrinsics.N;
class Counter { @N.External private final ColdPort port; Counter(ColdPort port) { this.port = port; } int read() { return port.publish(7); } }
class ColdPort { native int publish(int value); }
class Beans { static final Counter ENTRY = new Counter(null); }
