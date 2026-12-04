class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean first) {
        try {
            if (first) throw new IllegalArgumentException("alpha");
            int[] empty = {};
            return empty[0];
        } catch (IllegalArgumentException | ArrayIndexOutOfBoundsException seen) {
            throw seen;
        }
    }
}
