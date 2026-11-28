class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean fail) {
        try {
            if (fail) throw new RuntimeException("original");
            return 7;
        } catch (RuntimeException seen) {
            throw seen;
        }
    }
}
