class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean fail) {
        int x = 1;
        try {
            if (fail) { x = 2; throw new IllegalArgumentException(); }
            x = 4;
        } catch (IllegalArgumentException caught) { x = x + 7; } finally { x = x * 2; }
        return x;
    }
}
