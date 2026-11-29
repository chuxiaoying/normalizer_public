import normalizer.intrinsics.N;
class Probe { native int read(int value); }
class GuardWithProbe {
    @N.EntryState
    boolean stored;
    static final GuardWithProbe INSTANCE = new GuardWithProbe(new Probe());
    @N.External
    private final Probe probe;
    GuardWithProbe(Probe probe) { this.probe = probe; }
    int allowed(boolean active, int value) {
        boolean ok = active ? probe.read(value) > 0 : false;
        if (ok) {
            stored = true;
            return 1;
        }
        return 0;
    }
}
