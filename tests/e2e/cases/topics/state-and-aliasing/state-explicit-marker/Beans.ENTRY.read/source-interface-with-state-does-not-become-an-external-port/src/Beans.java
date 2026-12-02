import normalizer.intrinsics.N;
interface ColdPort { int MAX = 3; int publish(int x); } class Use { @N.External final ColdPort port; Use(ColdPort port) { this.port=port; } int read(){return port.publish(2);} } class Beans { static final Use ENTRY = new Use(null); }
