class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean priority) {
        int units = 0;
        try {
            units = priority ? 9 : 4;
        } finally {
            units++;
        }
        return units;
    }
}
