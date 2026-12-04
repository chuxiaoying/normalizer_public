import normalizer.intrinsics.N;

interface KeyedSource {
    default int read(int value) { return value + 7; }
}
class RemoteProbe implements KeyedSource {
    native int read();
}
class Probe {
    static int read(int value) { return 1009; }
}
class RiskService {
    @N.External private final RemoteProbe Probe;
    RiskService(RemoteProbe probe) { this.Probe = probe; }
    int riskScore(int value) { return this.Probe.read(value); }
}
class Beans {
    static final RiskService ENTRY = new RiskService(new RemoteProbe());
}
