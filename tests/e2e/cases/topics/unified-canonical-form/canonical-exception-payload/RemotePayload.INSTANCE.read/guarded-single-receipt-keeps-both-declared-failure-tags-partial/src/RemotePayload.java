import normalizer.intrinsics.N;

class AlphaFault extends RuntimeException {}
class ZuluFault extends RuntimeException {}
class Rates { native int read(int input) throws ZuluFault, AlphaFault; }

class RemotePayload {
    static final RemotePayload INSTANCE = new RemotePayload(new Rates());
    @N.External private final Rates rates;

    RemotePayload(Rates rates) { this.rates = rates; }

    int read(int input, boolean enabled) {
        if (enabled) return rates.read(input);
        return 0;
    }
}
