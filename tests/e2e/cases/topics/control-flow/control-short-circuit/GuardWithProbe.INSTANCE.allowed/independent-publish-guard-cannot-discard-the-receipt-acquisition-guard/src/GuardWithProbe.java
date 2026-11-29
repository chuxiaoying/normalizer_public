import normalizer.intrinsics.N;

class GuardWithProbe {
    static final GuardWithProbe INSTANCE = new GuardWithProbe(new Probe());

    @N.External
    private final Probe probe;

    GuardWithProbe(Probe probe) { this.probe = probe; }

    boolean allowed(boolean active, int value, boolean emit) {
        boolean allowed = active && probe.read(value) > 0;
        int amount = allowed ? value + 1 : value;
        if (emit) probe.publish(amount);
        return allowed;
    }
}

class Probe { native int read(int value); native void publish(int amount); }
