import normalizer.intrinsics.N;

class GuardWithProbe {
    static final GuardWithProbe INSTANCE = new GuardWithProbe(new Probe());

    @N.External
    private final Probe probe;

    GuardWithProbe(Probe probe) { this.probe = probe; }

    boolean allowed(int[] values) {
        probe.publish(values[-1] > 0);
        return true;
    }
}

class Probe { native void publish(boolean allowed); }
