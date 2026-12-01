import normalizer.intrinsics.N;

class ExternalTypeDemo {
    @N.External
    private final Records port;

    ExternalTypeDemo(Records port) {
        this.port = port;
    }

    int label() {
        port.submit("parcel");
        return 5;
    }
}

class Records {
    native void submit(int quantity);
}

class Beans {
    static final ExternalTypeDemo ENTRY = new ExternalTypeDemo(new Records());
}
