import normalizer.intrinsics.N;

class Counter {
    @N.External
    private final UpdatePort port;

    @N.EntryState
    int value;

    Counter(UpdatePort port) {
        this.port = port;
    }

    int read(int adjustment) {
        value += adjustment;
        return port.publish(value);
    }
}

class UpdatePort {
    native int publish(int updatedValue);
}

class Beans {
    static final Counter ENTRY = new Counter(new UpdatePort());

    static {
        ENTRY.value = 7;
    }
}
