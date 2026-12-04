class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read() {
        int x = 1;
        try {
            try { x = 2; throw new IllegalArgumentException(); }
            finally { x = x + 3; }
        } catch (IllegalArgumentException caught) { return x; }
    }
}
