import normalizer.intrinsics.N;

class AlphaFault extends RuntimeException {}
class ZuluFault extends RuntimeException {}
class Rates { native int read(int input) throws ZuluFault, AlphaFault; }

class RemotePayload {
    static final RemotePayload INSTANCE = new RemotePayload(new Rates());
    @N.External private final Rates rates;
    RemotePayload(Rates rates) { this.rates = rates; }

    void read(int input, boolean active) {
        N.currentTimeMillis();
        if (input > 0 && active) rates.read(input);
    }
}
