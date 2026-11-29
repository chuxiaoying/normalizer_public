import normalizer.intrinsics.N;

record Readout(boolean active, long remaining, String label) {}

class Counter {
    @N.EntryState boolean active;
    @N.EntryState long remaining;
    @N.EntryState String label;

    Counter(boolean initialActive, long initialRemaining, String initialLabel) {
        this.active = initialActive;
        this.remaining = initialRemaining;
        this.label = initialLabel;
    }

    Readout read() {
        return new Readout(this.active, this.remaining, this.label);
    }
}

class Beans {
    static final Counter ENTRY = new Counter(true, 4294967296L, "startup");
}
