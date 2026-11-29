import normalizer.intrinsics.N;

class Greeting {
    static String label() {
        return reject();
    }

    @N.Nullable
    private static String reject() {
        N.currentTimeMillis();
        throw new IllegalArgumentException("no label");
    }
}
