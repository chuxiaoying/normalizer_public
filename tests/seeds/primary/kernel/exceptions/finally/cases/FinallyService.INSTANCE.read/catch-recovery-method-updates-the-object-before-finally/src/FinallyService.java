class Quote {
    int units;
    void recover() { units = 6; }
}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean failed) {
        Quote quote = new Quote();
        try {
            if (failed) throw new IllegalArgumentException();
            quote.units = 4;
        } catch (IllegalArgumentException failure) {
            quote.recover();
        } finally {
            quote.units += 1;
        }
        return quote.units;
    }
}
