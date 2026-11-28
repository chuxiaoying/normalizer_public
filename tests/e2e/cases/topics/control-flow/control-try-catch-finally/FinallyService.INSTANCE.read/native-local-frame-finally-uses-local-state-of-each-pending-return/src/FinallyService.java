class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean fail) {
        int x = 1;
        try {
            if (fail) { x = 2; return 7; }
            x = 4;
            return 9;
        } finally { return x + 3; }
    }
}
