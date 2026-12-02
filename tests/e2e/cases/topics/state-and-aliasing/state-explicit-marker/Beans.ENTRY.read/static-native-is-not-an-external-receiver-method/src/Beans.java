import normalizer.intrinsics.N;
class ClosedPort { native static int publish(int x); } class Use { @N.External final ClosedPort port; Use(ClosedPort port) { this.port=port; } int read(){return port.publish(2);} } class Beans { static final Use ENTRY = new Use(new ClosedPort()); }
