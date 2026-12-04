import normalizer.intrinsics.N;
class Probe { native int read(int value) throws Unavailable; }
class Unavailable extends RuntimeException {}
class GuardWithProbe {
    static final GuardWithProbe INSTANCE = new GuardWithProbe(new Probe());
    @N.External
    private final Probe probe;
    GuardWithProbe(Probe probe) { this.probe = probe; }
    int allowed(boolean active, boolean blocked, int value) {
        if (blocked) throw new IllegalArgumentException();
        if (!active) return 5;
        return probe.read(value);
    }
}
