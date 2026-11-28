class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read() {
        int x = 1;
        try { x = 2; } finally { x = x + 3; }
        return x;
    }
}
