import normalizer.intrinsics.N;

class Probe {
    native int read();
}

class GuardWithProbe {
    static final GuardWithProbe INSTANCE = new GuardWithProbe(new Probe());

    @N.External
    private final Probe probe;

    GuardWithProbe(Probe probe) {
        this.probe = probe;
    }

    boolean unavailableDecision() {
        throw new IllegalArgumentException();
    }

    int allowed() {
        return unavailableDecision() ? probe.read() : 0;
    }
}
