class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read() {
        int x = 1;
        try {
            try { x = 2; return x; } finally { x = x + 3; }
        } finally { return x * 2; }
    }
}
